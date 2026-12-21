// XML excludes @ and unbound namespace prefixes. Keep source byte offsets intact.
pub fn normalize(xml: &str) -> String {
    let mut out = xml.as_bytes().to_vec();
    let mut tag = false;
    let mut quote = None;
    let mut i = 0;
    while i < out.len() {
        let c = out[i];
        if let Some(q) = quote {
            if c == q {
                quote = None
            }
        } else if !tag && out[i..].starts_with(b"<!--") {
            i += xml[i..].find("-->").unwrap_or(xml.len() - i) + 2;
        } else if c == b'<' {
            tag = true
        } else if c == b'>' {
            tag = false
        } else if tag && matches!(c, b'\'' | b'"') {
            quote = Some(c)
        } else if tag && i > 0 && out[i - 1].is_ascii_whitespace() {
            if out[i..].starts_with(b"@[") || out[i..].starts_with(b"v-on:[") {
                for b in &mut out[i..] {
                    if b.is_ascii_whitespace() || matches!(*b, b'=' | b'>') {
                        break;
                    }
                    if matches!(*b, b'[' | b']') {
                        *b = b'_';
                    }
                }
            }
            if out[i..].starts_with(b"v-bind:") {
                out[i + 6] = b'-';
            }
            if out[i..].starts_with(b"v-on:") {
                out[i + 4] = b'-';
                if out[i..].starts_with(b"v-on-update:") {
                    out[i + 11] = b'-';
                }
            }
            if out[i..].starts_with(b"v-slot:") {
                out[i + 6] = b'-'
            }
            if out[i..].starts_with(b"@update:") {
                out[i + 7] = b'-'
            }
            if c == b'#'
                || c == b'@'
                || out[i..].starts_with(b":class")
                || out[i..].starts_with(b":style")
                || out[i..].starts_with(b":aria-label")
                || out[i..].starts_with(b":accessible-label")
            {
                out[i] = b'_'
            }
            if out[i..].starts_with(b"v-model:") {
                out[i + 7] = b'-'
            }
        }
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

/// Insert empty XML values for presence attributes. Keep the insertion
/// points so every diagnostic and attribute still addresses the source SFC.
#[derive(Default)]
pub struct Expanded {
    pub xml: String,
    inserts: Vec<(usize, usize)>,
}
impl Expanded {
    pub fn source(&self, offset: usize) -> usize {
        let count = self.inserts.partition_point(|&(end, _)| end <= offset);
        offset - self.inserts[..count].last().map_or(0, |p| p.1)
    }
    fn insert(&mut self, extra: &str) {
        self.xml.push_str(extra);
        let added = self.inserts.last().map_or(0, |p| p.1) + extra.len();
        self.inserts.push((self.xml.len(), added));
    }
}
pub fn expand(src: &str) -> Expanded {
    let mut result = Expanded::default();
    let mut start = 0;
    {
        let bytes = src.as_bytes();
        let mut tag = false;
        let mut quote = None;
        let mut interpolation = false;
        let mut i = 0;
        while i < bytes.len() {
            let c = bytes[i];
            if !tag && bytes[i..].starts_with(b"{{") {
                interpolation = true
            }
            if !tag && bytes[i..].starts_with(b"}}") {
                interpolation = false
            }
            if (quote.is_some() || interpolation)
                && (c == b'<'
                    || c == b'&'
                        && !["&amp;", "&lt;", "&gt;", "&quot;", "&apos;", "&#"]
                            .iter()
                            .any(|s| src[i..].starts_with(s)))
            {
                result.xml.push_str(&src[start..i + 1]);
                start = i + 1;
                if c == b'<' {
                    result.xml.pop();
                    result.xml.push('&');
                    result.insert("lt;")
                } else {
                    result.insert("amp;")
                }
            } else if let Some(q) = quote {
                if q == c {
                    quote = None
                }
            } else if !tag && bytes[i..].starts_with(b"<!--") {
                i += src[i..].find("-->").unwrap_or(bytes.len() - i) + 2;
            } else if c == b'<' {
                tag = true
            } else if c == b'>' {
                tag = false
            } else if tag && matches!(c, b'\'' | b'"') {
                quote = Some(c)
            } else if tag
                && bytes[i - 1].is_ascii_whitespace()
                && (c.is_ascii_alphabetic() || matches!(c, b'#' | b':'))
            {
                let end = i + bytes[i..]
                    .iter()
                    .take_while(|b| !b.is_ascii_whitespace() && !matches!(b, b'=' | b'/' | b'>'))
                    .count();
                let key = &src[i..end];
                if !src[end..].trim_start().starts_with('=') {
                    if let Some(binding) = key
                        .strip_prefix(':')
                        .or_else(|| key.strip_prefix("v-bind:"))
                        && !binding.is_empty()
                        && binding
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                    {
                        let mut name = String::new();
                        for part in binding.split('-') {
                            if name.is_empty() {
                                name.push_str(part)
                            } else if let Some((first, rest)) = part.split_at_checked(1) {
                                name.push_str(&first.to_ascii_uppercase());
                                name.push_str(rest);
                            }
                        }
                        result.xml.push_str(&src[start..end]);
                        result.insert(&format!("=\"{name}\""));
                        start = end;
                    } else if !key.starts_with("v-") && !key.starts_with(':')
                        || key.starts_with("v-slot:")
                        || key == "v-else"
                    {
                        result.xml.push_str(&src[start..end]);
                        result.insert("=\"\"");
                        start = end;
                    }
                }
                i = end;
                continue;
            }
            i += 1;
        }
    }
    result.xml.push_str(&src[start..]);
    result
}
