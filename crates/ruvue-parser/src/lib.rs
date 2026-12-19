#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

/// One borrowed outer block.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Block<'a> {
    /// Raw opening-tag attributes with surrounding whitespace trimmed.
    pub attributes: &'a str,
    /// Block contents without the enclosing tags.
    pub body: &'a str,
}

/// The outer blocks of one component. The source must outlive all borrowed slices.
#[derive(Debug, PartialEq, Eq)]
pub struct Component<'a> {
    /// The required outer template.
    pub template: Block<'a>,
    /// The optional script, in its original language.
    pub script: Option<Block<'a>>,
    /// All style blocks, possibly empty.
    pub styles: Vec<Block<'a>>,
}

/// A block boundary or structure error.
#[derive(Debug, PartialEq, Eq)]
pub struct Error {
    /// Zero-based UTF-8 byte offset.
    pub offset: usize,
    /// Short diagnostic without location information.
    pub message: &'static str,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at byte {}", self.message, self.offset)
    }
}
impl std::error::Error for Error {}

// A named slot can contain nested template blocks. Ignore quoted attributes
// and comments when locating the closing tag of the outer template.
fn split_template(body: &str) -> Option<(&str, &str)> {
    let mut rest = body;
    let mut depth = 0;
    while let Some(start) = rest.find('<') {
        if let Some((_, tail)) = rest[..start].rsplit_once("{{")
            && !tail.contains("}}")
            && let Some((_, after)) = rest[start..].split_once("}}")
        {
            rest = after;
            continue;
        }
        rest = &rest[start..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.split_once("-->")?.1;
            continue;
        }
        if let Some(tail) = rest.strip_prefix("</template>") {
            if depth == 0 {
                return Some((&body[..body.len() - rest.len()], tail));
            }
            depth -= 1;
            rest = tail;
            continue;
        }
        let mut quote = None;
        let end = rest.find(|c| {
            if quote == Some(c) {
                quote = None
            } else if quote.is_none() {
                match c {
                    '>' => return true,
                    '\'' | '"' => quote = Some(c),
                    _ => {}
                }
            }
            false
        })?;
        let tag = rest[..end].trim_end();
        if tag
            .strip_prefix("<template")
            .is_some_and(|s| s.is_empty() || s.starts_with(char::is_whitespace))
            && !tag.ends_with('/')
        {
            depth += 1
        }
        rest = &rest[end + 1..];
    }
    None
}

// A closing tag inside a Rust comment, string, raw string or character
// literal is part of the module. Leave all other syntax to syn and rustc.
fn rust_block(src: &str) -> Option<(&str, &str)> {
    let b = src.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let rest = &b[i..];
        if rest.starts_with(b"</script>") {
            return Some((&src[..i], &src[i + 9..]));
        }
        if rest.starts_with(b"//") {
            i += rest.iter().position(|&c| c == b'\n')?;
        } else if rest.starts_with(b"/*") {
            i += 2;
            let mut n = 1;
            while n > 0 {
                if b.get(i..)?.starts_with(b"/*") {
                    n += 1;
                    i += 2;
                } else if b[i..].starts_with(b"*/") {
                    n -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
        } else if b[i] == b'r' {
            i += 1;
            let hashes = b[i..].iter().take_while(|&&c| c == b'#').count();
            if b.get(i + hashes) == Some(&b'"') {
                i += hashes + 1;
                loop {
                    i += b[i..].iter().position(|&c| c == b'"')? + 1;
                    if b.get(i..i + hashes)?.iter().all(|&c| c == b'#') {
                        i += hashes;
                        break;
                    }
                }
            }
        } else if b[i] == b'"' {
            i += 1;
            loop {
                match b.get(i)? {
                    b'\\' => i += 2,
                    b'"' => {
                        i += 1;
                        break;
                    }
                    _ => i += 1,
                }
            }
        } else if b[i] == b'\'' && b.get(i + 2) == Some(&b'\'') {
            i += 3;
        } else if rest.starts_with(b"'\\") && b.get(i + 3) == Some(&b'\'') {
            i += 4;
        } else {
            i += 1;
        }
    }
    None
}

/// Split a component into borrowed blocks, collecting styles in source order.
///
/// # Errors
///
/// Returns an [`Error`] for invalid outer blocks or a missing template.
/// The offset is a byte index in `source` and may point to its end.
pub fn parse(source: &str) -> Result<Component<'_>, Error> {
    let mut rest = source;
    let mut styles = vec![];
    let (mut template, mut script, mut style) = (None, None, None);
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        let err = |message| Error {
            offset: source.len() - rest.len(),
            message,
        };
        let tag = rest
            .strip_prefix('<')
            .ok_or_else(|| err("expected opening tag"))?;
        let n = tag
            .find(|c: char| c.is_whitespace() || c == '>')
            .unwrap_or(tag.len());
        let (slot, close) = match &tag[..n] {
            "template" => (&mut template, "</template>"),
            "script" => (&mut script, "</script>"),
            "style" => (&mut style, "</style>"),
            _ => return Err(err("unknown block")),
        };
        if slot.is_some() {
            return Err(err("duplicate block"));
        }
        let mut quote = None;
        let end = tag
            .find(|c| {
                if Some(c) == quote {
                    quote = None;
                } else if quote.is_none() {
                    if c == '>' {
                        return true;
                    }
                    if c == '"' || c == '\'' {
                        quote = Some(c);
                    }
                }
                false
            })
            .ok_or_else(|| err("unclosed opening tag"))?;
        let attributes = tag[n..end].trim();
        if attributes.ends_with('/') || attributes.contains('<') {
            return Err(err("invalid opening tag"));
        }
        let body = &tag[end + 1..];
        let (body, tail) = if close == "</template>" {
            split_template(body)
        } else if close == "</script>" && attributes.contains("rust") && attributes.contains("lang")
        {
            rust_block(body)
        } else {
            body.split_once(close)
        }
        .ok_or_else(|| err("missing closing tag"))?;
        *slot = Some(Block { attributes, body });
        if close == "</style>" {
            styles.push(style.take().unwrap());
        }
        rest = tail;
    }
    Ok(Component {
        template: template.ok_or(Error {
            offset: source.len(),
            message: "missing template",
        })?,
        script,
        styles,
    })
}

#[test]
fn unicode_and_quotes() {
    let c = parse("<script setup lang='js'>value✓</script><template test='>'>Hello</template>")
        .unwrap();
    assert_eq!(c.template.body, "Hello");
    assert_eq!(c.script.unwrap().body, "value✓");
}
#[test]
fn rejects_invalid_blocks() {
    for input in [
        "",
        "<template>",
        "<script></script>",
        "<template></template><template></template>",
        "<foo></foo>",
        "<template />",
    ] {
        assert!(parse(input).is_err());
    }
}

#[test]
fn nested_templates_keep_borrowed_ranges() {
    let body =
        r#"<Card><!-- </template> --><template #icon><text title=">">OK</text></template></Card>"#;
    let source = format!("<template>{body}</template><style scoped></style>");
    assert_eq!(parse(&source).unwrap().template.body, body);
    assert!(parse("<template><template #icon></template>").is_err());
}

#[test]
fn rust_preserves_delimiters() {
    let src = r###"<script lang="rust">
// </script>
/* nested /* </script> */ works */
const S: &str = r##"literal " </script>"##;
fn s<'a>(x:&'a str)->&'a str {let _='"';let _="</script>";x}
</script><template><div/></template>"###;
    assert!(parse(src).unwrap().script.unwrap().body.ends_with("x}\n"));
}
