//! Build-time subset of the little-endian ICU 78 package supplied by Skia.
//! Repack whole entries only. Rule tables, resource bundle fallback, original
//! data headers (including copyright notices) and item padding stay intact.

const PREFIX: &str = "icudt78l/";
const CORE: &[&str] = &[
    "langInfo.res",
    "nfkc.nrm",
    "nfkc_cf.nrm",
    "uts46.nrm",
    "uemoji.icu",
    "ulayout.icu",
];
const DICTIONARIES: &[&str] = &[
    "brkitr/cjdict.dict",
    "brkitr/thaidict.dict",
    "brkitr/laodict.dict",
    "brkitr/khmerdict.dict",
    "brkitr/burmesedict.dict",
];

struct Entry<'a> {
    name: &'a str,
    bytes: &'a [u8],
}

// All offsets in CmnD v1 are relative to the count word, not the file.
fn word(data: &[u8], offset: usize) -> Result<usize, String> {
    let bytes = data.get(offset..offset + 4).ok_or("truncated ICU data")?;
    Ok(u32::from_le_bytes(bytes.try_into().unwrap()) as usize)
}

fn header_size(data: &[u8]) -> Result<usize, String> {
    let header = data.get(..24).ok_or("truncated ICU header")?;
    let size = u16::from_le_bytes([header[0], header[1]]) as usize;
    // DataHeader magic, UDataInfo size, reserved, little endian, ASCII, UChar width.
    if header[2..12] != [0xda, 0x27, 20, 0, 0, 0, 0, 0, 2, 0]
        || size < 24
        || size % 16 != 0
        || size >= data.len()
    {
        return Err("invalid or unsupported ICU data header".into());
    }
    Ok(size)
}

fn check_item(name: &str, bytes: &[u8]) -> Result<(), String> {
    let payload = &bytes[header_size(bytes)?..];
    // Validate the declared extent of each retained format against its TOC
    // slice. Resource bundle indexes count 32-bit words, others count bytes.
    let (format, major, size) = match name.rsplit_once('.').map(|(_, ext)| ext) {
        Some("res") => (
            b"ResB",
            2..=3,
            word(payload, 16)?
                .checked_mul(4)
                .ok_or("oversized ICU bundle")?,
        ),
        Some("brk") => (b"Brk ", 6..=6, word(payload, 8)?),
        Some("dict") => (b"Dict", 1..=1, word(payload, 12)?),
        Some("nrm") => (b"Nrm2", 5..=5, word(payload, 28)?),
        _ if name == "uemoji.icu" => (b"Emoj", 1..=1, word(payload, 52)?),
        _ if name == "ulayout.icu" => (b"Layo", 1..=1, word(payload, 28)?),
        _ => return Ok(()),
    };
    if &bytes[12..16] != format
        || !major.contains(&bytes[16])
        || size > payload.len()
        || payload.len() - size >= 16
    {
        return Err(format!("invalid ICU entry format or extent for {name}"));
    }
    Ok(())
}

fn read(data: &[u8]) -> Result<(&[u8], Vec<Entry<'_>>), String> {
    if data.len() > i32::MAX as usize || data.len() % 16 != 0 {
        return Err("invalid ICU package size".into());
    }
    let (header, body) = data.split_at(header_size(data)?);
    if &header[12..20] != b"CmnD\x01\0\0\0" {
        return Err("expected ICU CmnD v1".into());
    }
    let count = word(body, 0)?;
    if count == 0 || count > (body.len() - 4) / 8 {
        return Err("invalid ICU entry count".into());
    }
    let mut next_name = 4 + count * 8;
    let first = word(body, 8)?;
    let names = body.get(..first).ok_or("ICU name table exceeds package")?;
    let mut entries = Vec::new();
    let mut previous = "";
    for index in 0..count {
        let row = 4 + index * 8;
        let offset = word(body, row)?;
        let start = word(body, row + 4)?;
        let end = if index + 1 == count {
            body.len()
        } else {
            word(body, row + 12)?
        };
        if offset != next_name || start % 16 != 0 || start >= end || end > body.len() {
            return Err(format!("invalid ICU TOC offsets at row {index}"));
        }
        let tail = names.get(offset..).ok_or("ICU name outside table")?;
        let len = tail
            .iter()
            .position(|&b| b == 0)
            .ok_or("unterminated ICU name")?;
        let name = std::str::from_utf8(&tail[..len])
            .ok()
            .and_then(|s| s.strip_prefix(PREFIX))
            .ok_or("expected an icudt78l package")?;
        if name <= previous
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/_-.".contains(&b))
            || name.split('/').any(|part| matches!(part, "" | "." | ".."))
        {
            return Err(format!("invalid or unordered ICU entry at row {index}"));
        }
        next_name = offset + len + 1;
        previous = name;
        let bytes = &body[start..end];
        check_item(name, bytes)?;
        entries.push(Entry { name, bytes });
    }
    if names.len() - next_name >= 16 || names[next_name..].iter().any(|&b| b != 0xaa) {
        return Err("invalid ICU name padding".into());
    }
    Ok((header, entries))
}

fn write(header: &[u8], entries: &[Entry<'_>]) -> Vec<u8> {
    // The output is a subset of a validated package bounded by i32::MAX.
    let names_end = 4
        + entries.len() * 8
        + entries
            .iter()
            .map(|e| PREFIX.len() + e.name.len() + 1)
            .sum::<usize>();
    let data_start = (names_end + 15) & !15;
    let mut out = Vec::with_capacity(
        header.len() + data_start + entries.iter().map(|e| e.bytes.len()).sum::<usize>(),
    );
    out.extend_from_slice(header);
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    out.resize(header.len() + 4 + entries.len() * 8, 0);
    let mut position = data_start;
    for (i, entry) in entries.iter().enumerate() {
        let row = header.len() + 4 + i * 8;
        let offset = out.len() - header.len();
        out[row..row + 4].copy_from_slice(&(offset as u32).to_le_bytes());
        out[row + 4..row + 8].copy_from_slice(&(position as u32).to_le_bytes());
        out.extend_from_slice(PREFIX.as_bytes());
        out.extend_from_slice(entry.name.as_bytes());
        out.push(0);
        position += entry.bytes.len();
    }
    out.resize(header.len() + data_start, 0xaa);
    for entry in entries {
        out.extend_from_slice(entry.bytes);
    }
    out
}

fn has(entries: &[Entry<'_>], name: &str) -> bool {
    entries
        .binary_search_by(|entry| entry.name.cmp(name))
        .is_ok()
}

// Accept language[-Script][-REGION]. Keep every brkitr locale bundle, so
// regional lookup (including zh_Hant) still follows ICU's own fallback rules.
fn language(tag: &str, entries: &[Entry<'_>]) -> Result<String, String> {
    let mut parts = tag.split(['-', '_']);
    let base = parts.next().unwrap().to_ascii_lowercase();
    let mut region = parts.next();
    if region.is_some_and(|s| s.len() == 4 && s.bytes().all(|b| b.is_ascii_alphabetic())) {
        region = parts.next();
    }
    if !(2..=3).contains(&base.len())
        || !base.bytes().all(|b| b.is_ascii_alphabetic())
        || !has(entries, &format!("{base}.res"))
        || !region.is_none_or(|s| {
            (s.len() == 2 && s.bytes().all(|b| b.is_ascii_alphabetic()))
                || (s.len() == 3 && s.bytes().all(|b| b.is_ascii_digit()))
        })
        || parts.next().is_some()
    {
        return Err(format!(
            "unsupported ICU language {tag:?}, expected language[-Script][-REGION]"
        ));
    }
    Ok(base)
}

pub fn filter(data: &[u8], preset: &str, languages: &[&str]) -> Result<Vec<u8>, String> {
    let (header, mut entries) = read(data)?;
    if preset != "custom" && !languages.is_empty() {
        return Err("an ICU language list requires the custom preset".into());
    }
    let mut selected = [false; DICTIONARIES.len()];
    match preset {
        "minimal" => {}
        "cjk" => selected[0] = true,
        "multilingual" => selected.fill(true),
        "full" => return Ok(data.to_vec()),
        "custom" if languages.is_empty() => {
            return Err("custom ICU needs at least one language".into());
        }
        "custom" => {
            for tag in languages {
                let index = match language(tag, &entries)?.as_str() {
                    "zh" | "ja" | "ko" => 0,
                    "th" => 1,
                    "lo" => 2,
                    "km" => 3,
                    "my" => 4,
                    _ => continue,
                };
                selected[index] = true;
            }
        }
        _ => return Err(format!("unknown ICU preset {preset:?}")),
    }
    for name in CORE.iter().chain(&[
        "brkitr/root.res",
        "brkitr/res_index.res",
        "brkitr/jaml.res",
        "brkitr/char.brk",
        "brkitr/word.brk",
        "brkitr/line.brk",
        "brkitr/sent.brk",
    ]) {
        if !has(&entries, name) {
            return Err(format!("missing ICU resource {name}"));
        }
    }
    for (i, name) in DICTIONARIES.iter().enumerate() {
        if selected[i] && !has(&entries, name) {
            return Err(format!("missing ICU dictionary {name}"));
        }
    }
    entries.retain(|entry| {
        let name = entry.name;
        if !name.starts_with("brkitr/") {
            return CORE.contains(&name);
        }
        !name.ends_with(".dict")
            || DICTIONARIES
                .iter()
                .position(|&d| d == name)
                .is_some_and(|i| selected[i])
    });
    Ok(write(header, &entries))
}
