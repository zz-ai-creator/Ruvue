//! CSS font feature groups shared by style lowering and feature queries.
pub const VARIANTS: &[&str] = &[
    "font-variant-ligatures",
    "font-variant-caps",
    "font-variant-numeric",
    "font-variant-east-asian",
    "font-variant-alternates",
];

pub type Feature = ([u8; 4], u16);
pub fn variant(key: &str, value: &str) -> Option<Vec<Feature>> {
    if key != "font-kerning" && !VARIANTS.contains(&key) {
        return None;
    }
    let lower = value.trim().to_ascii_lowercase();
    let value = lower.as_str();
    let mut tags = vec![];
    if value == "normal" && key != "font-kerning" || key == "font-kerning" && value == "auto" {
        return Some(tags);
    }
    if key == "font-variant-ligatures" && value == "none" {
        return Some(
            [*b"liga", *b"clig", *b"dlig", *b"hlig", *b"calt"]
                .map(|tag| (tag, 0))
                .to_vec(),
        );
    }
    let mut seen = 0u16;
    for word in value.split_whitespace() {
        let (slot, tag, on) = match (key, word) {
            ("font-variant-alternates", "historical-forms") => (0, *b"hist", true),
            ("font-variant-east-asian", word) => match word {
                "jis78" => (0, *b"jp78", true),
                "jis83" => (0, *b"jp83", true),
                "jis90" => (0, *b"jp90", true),
                "jis04" => (0, *b"jp04", true),
                "simplified" => (0, *b"smpl", true),
                "traditional" => (0, *b"trad", true),
                "full-width" => (1, *b"fwid", true),
                "proportional-width" => (1, *b"pwid", true),
                "ruby" => (2, *b"ruby", true),
                _ => return None,
            },
            ("font-kerning", "normal" | "none") => (0, *b"kern", word == "normal"),
            ("font-variant-numeric", "lining-nums" | "oldstyle-nums") => (
                0,
                if word == "lining-nums" {
                    *b"lnum"
                } else {
                    *b"onum"
                },
                true,
            ),
            ("font-variant-numeric", "proportional-nums" | "tabular-nums") => (
                1,
                if word == "tabular-nums" {
                    *b"tnum"
                } else {
                    *b"pnum"
                },
                true,
            ),
            ("font-variant-numeric", "diagonal-fractions" | "stacked-fractions") => (
                2,
                if word == "diagonal-fractions" {
                    *b"frac"
                } else {
                    *b"afrc"
                },
                true,
            ),
            ("font-variant-numeric", "ordinal") => (3, *b"ordn", true),
            ("font-variant-numeric", "slashed-zero") => (4, *b"zero", true),
            ("font-variant-caps", "small-caps" | "all-small-caps") => {
                if word == "all-small-caps" {
                    tags.push((*b"c2sc", 1));
                }
                (0, *b"smcp", true)
            }
            ("font-variant-ligatures", word) => {
                let on = !word.starts_with("no-");
                match word.strip_prefix("no-").unwrap_or(word) {
                    "common-ligatures" => {
                        tags.push((*b"clig", u16::from(on)));
                        (0, *b"liga", on)
                    }
                    "discretionary-ligatures" => (1, *b"dlig", on),
                    "historical-ligatures" => (2, *b"hlig", on),
                    "contextual" => (3, *b"calt", on),
                    _ => return None,
                }
            }
            _ => return None,
        };
        if seen & (1 << slot) != 0 {
            return None;
        }
        seen |= 1 << slot;
        tags.push((tag, u16::from(on)));
    }
    (!tags.is_empty()).then_some(tags)
}

/// Parse all groups before applying the shorthand so invalid combinations are atomic.
pub fn shorthand(value: &str) -> Option<std::collections::BTreeMap<&'static str, Vec<Feature>>> {
    let lower = value.trim().to_ascii_lowercase();
    let mut words = std::collections::BTreeMap::<&str, Vec<&str>>::new();
    match lower.as_str() {
        "" => return None,
        "normal" => {}
        "none" => {
            words.insert("font-variant-ligatures", vec!["none"]);
        }
        _ => {
            for word in lower.split_ascii_whitespace() {
                if matches!(word, "normal" | "none") {
                    return None;
                }
                let key = VARIANTS
                    .iter()
                    .copied()
                    .find(|key| variant(key, word).is_some())?;
                words.entry(key).or_default().push(word);
            }
        }
    }

    words
        .into_iter()
        .map(|(key, parts)| Some((key, variant(key, &parts.join(" "))?)))
        .collect()
}

/// Longhand values in a non-system font shorthand. Keep the size and line
/// tokens separate because their relative units have different bases.
pub struct Font {
    pub italic: bool,
    pub small_caps: bool,
    pub weight: u16,
    pub size: String,
    pub line: String,
    pub families: Vec<String>,
}

fn measure(p: &mut cssparser::Parser<'_>, line: bool) -> Option<String> {
    use cssparser::Token;
    let start = p.position();
    match p.next().ok()? {
        Token::Dimension { unit, value, .. }
            if *value > 0.
                && value.is_finite()
                && matches!(
                    unit.to_ascii_lowercase().as_str(),
                    "px" | "em" | "rem" | "pt" | "pc" | "q" | "cm" | "mm" | "in"
                ) => {}
        Token::Percentage { unit_value, .. } if *unit_value > 0. && unit_value.is_finite() => {}
        Token::Number { value, .. } if line && *value > 0. && value.is_finite() => {}
        Token::Ident(name) if line && name.eq_ignore_ascii_case("normal") => {
            return Some("normal".into());
        }
        _ => return None,
    }
    Some(p.slice_from(start).trim().to_owned())
}

pub fn font(value: &str) -> Option<Font> {
    use cssparser::{Parser, Token};
    let mut p = Parser::new(value);
    let (mut italic, mut small_caps, mut weight) = (false, false, None);
    let mut count = 0;
    loop {
        let state = p.state();
        match p.next().ok()? {
            Token::Ident(v) => match v.to_ascii_lowercase().as_str() {
                "normal" => {}
                "italic" if !italic => italic = true,
                "small-caps" if !small_caps => small_caps = true,
                "bold" if weight.is_none() => weight = Some(700),
                _ => return None,
            },
            Token::Number { value, .. }
                if weight.is_none() && (1.0..=1000.0).contains(value) && value.fract() == 0. =>
            {
                weight = Some(*value as u16)
            }
            _ => {
                p.reset(&state);
                break;
            }
        }
        count += 1;
        if count > 4 {
            return None;
        }
    }
    let size = measure(&mut p, false)?;
    let line = if p.try_parse(|q| q.expect_delim('/')).is_ok() {
        measure(&mut p, true)?
    } else {
        "normal".into()
    };
    let mut families = vec![];
    loop {
        let family = if let Ok(name) = p.try_parse(|q| q.expect_string().map(|s| s.to_string())) {
            name
        } else {
            let mut names = vec![];
            while let Ok(name) = p.try_parse(|q| q.expect_ident_cloned()) {
                if matches!(
                    name.to_ascii_lowercase().as_str(),
                    "inherit" | "initial" | "unset" | "revert" | "revert-layer" | "default"
                ) {
                    return None;
                }
                names.push(name.to_string());
            }
            names.join(" ")
        };
        if family.is_empty() {
            return None;
        }
        families.push(family);
        if p.is_exhausted() {
            break;
        }
        p.expect_comma().ok()?;
    }
    Some(Font {
        italic,
        small_caps,
        weight: weight.unwrap_or(400),
        size,
        line,
        families,
    })
}
