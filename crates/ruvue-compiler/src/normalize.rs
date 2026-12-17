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
            if c == b'@' || out[i..].starts_with(b":class") {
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
