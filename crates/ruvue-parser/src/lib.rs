#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

/// One borrowed outer block.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Block<'a> {
    pub attributes: &'a str,
    pub body: &'a str,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Component<'a> {
    pub template: Block<'a>,
    pub script: Option<Block<'a>>,
    pub style: Option<Block<'a>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Error {
    pub offset: usize,
    pub message: &'static str,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at byte {}", self.message, self.offset)
    }
}
impl std::error::Error for Error {}

/// Split a component into its outer blocks without allocating.
pub fn parse(source: &str) -> Result<Component<'_>, Error> {
    let mut rest = source;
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
        let (body, tail) = tag[end + 1..]
            .split_once(close)
            .ok_or_else(|| err("missing closing tag"))?;
        *slot = Some(Block { attributes, body });
        rest = tail;
    }
    Ok(Component {
        template: template.ok_or(Error {
            offset: source.len(),
            message: "missing template",
        })?,
        script,
        style,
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
