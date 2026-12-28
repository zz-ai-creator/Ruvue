//! Bounded selector subset over a borrowed tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnsupportedSelector;

#[derive(Default)]
struct Compound<'a> {
    tag: Option<&'a str>,
    ids: Vec<&'a str>,
    classes: Vec<&'a str>,
    attrs: Vec<(&'a str, Option<&'a str>)>,
    directions: u8,
}
/// Borrowed traversal. Implementations read the live template and mount in place.
#[doc(hidden)]
pub trait Tree {
    type Key;
    fn parent<'a>(&'a self, key: &Self::Key) -> Option<&'a Self::Key>;
    fn id(&self, key: &Self::Key) -> Option<&str>;
    fn attribute(&self, key: &Self::Key, name: &str) -> Option<&str> {
        if name.eq_ignore_ascii_case("id") {
            self.id(key)
        } else {
            None
        }
    }
    fn html_rtl(&self, _key: &Self::Key) -> bool {
        false
    }
    fn tag(&self, key: &Self::Key) -> &str;
    fn has_class(&self, key: &Self::Key, name: &str) -> bool;
}

impl Compound<'_> {
    fn matches<T: Tree>(&self, tree: &T, key: &T::Key) -> bool {
        if self.directions != 0 && self.directions != if tree.html_rtl(key) { 2 } else { 1 } {
            return false;
        }
        self.tag
            .is_none_or(|t| t.eq_ignore_ascii_case(tree.tag(key)))
            && self.attrs.iter().all(|(name, value)| {
                tree.attribute(key, name)
                    .is_some_and(|actual| value.is_none_or(|v| v == actual))
            })
            && self.ids.iter().all(|id| tree.id(key) == Some(*id))
            && self.classes.iter().all(|c| tree.has_class(key, c))
    }
}

const SPACE: [char; 5] = [' ', '\t', '\n', '\r', '\x0c'];
fn ident<'a>(rest: &mut &'a str) -> Result<&'a str, UnsupportedSelector> {
    let first = rest.strip_prefix('-').unwrap_or(rest);
    if !first
        .starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || (*rest).starts_with("--"))
    {
        return Err(UnsupportedSelector);
    }
    let n = rest
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        .count();
    let (value, tail) = rest.split_at(n);
    *rest = tail;
    Ok(value)
}

struct Step<'a> {
    test: Compound<'a>,
    direct: bool,
}
fn parse(mut rest: &str) -> Result<Vec<Vec<Step<'_>>>, UnsupportedSelector> {
    if rest.len() > 4096 {
        return Err(UnsupportedSelector);
    }
    let mut groups = Vec::new();
    loop {
        let mut steps = Vec::new();
        let mut direct = false;
        loop {
            rest = rest.trim_start_matches(SPACE);
            let start = rest.len();
            let mut test = Compound::default();
            if let Some(tail) = rest.strip_prefix('*') {
                rest = tail
            } else if !rest.starts_with(['.', '#', '[', ':']) {
                test.tag = Some(ident(&mut rest)?)
            }
            loop {
                if let Some(tail) = rest.strip_prefix('#') {
                    rest = tail;
                    test.ids.push(ident(&mut rest)?)
                } else if let Some(tail) = rest.strip_prefix('.') {
                    rest = tail;
                    test.classes.push(ident(&mut rest)?)
                } else if rest
                    .get(..5)
                    .is_some_and(|s| s.eq_ignore_ascii_case(":dir("))
                {
                    let (arg, tail) = rest[5..].split_once(')').ok_or(UnsupportedSelector)?;
                    let value = arg.trim_matches(SPACE);
                    test.directions |= if value.eq_ignore_ascii_case("ltr") {
                        1
                    } else if value.eq_ignore_ascii_case("rtl") {
                        2
                    } else {
                        return Err(UnsupportedSelector);
                    };
                    rest = tail;
                } else if let Some(tail) = rest.strip_prefix('[') {
                    rest = tail.trim_start_matches(SPACE);
                    let name = ident(&mut rest)?;
                    if !name.eq_ignore_ascii_case("id")
                        && !name.eq_ignore_ascii_case("role")
                        && !(name.len() > 5 && name.as_bytes()[..5].eq_ignore_ascii_case(b"data-"))
                    {
                        return Err(UnsupportedSelector);
                    }
                    rest = rest.trim_start_matches(SPACE);
                    let value = if let Some(rhs) = rest.strip_prefix('=') {
                        rest = rhs.trim_start_matches(SPACE);
                        let v = if rest.starts_with(['"', '\'']) {
                            let (v, tail) = rest[1..]
                                .split_once(rest.as_bytes()[0] as char)
                                .ok_or(UnsupportedSelector)?;
                            if v.contains(['\\', '\n', '\r', '\x0c', '\0']) {
                                return Err(UnsupportedSelector);
                            }
                            rest = tail;
                            v
                        } else {
                            ident(&mut rest)?
                        };
                        rest = rest.trim_start_matches(SPACE);
                        Some(v)
                    } else {
                        None
                    };
                    rest = rest.strip_prefix(']').ok_or(UnsupportedSelector)?;
                    test.attrs.push((name, value));
                } else {
                    break;
                }
            }
            if start == rest.len() {
                return Err(UnsupportedSelector);
            }
            steps.push(Step { test, direct });
            let trimmed = rest.trim_start_matches(SPACE);
            let space = trimmed.len() != rest.len();
            rest = trimmed;
            if rest.is_empty() || rest.starts_with(',') {
                break;
            }
            direct = rest.starts_with('>');
            if direct {
                rest = &rest[1..]
            } else if !space {
                return Err(UnsupportedSelector);
            }
        }
        groups.push(steps);
        if rest.is_empty() {
            return Ok(groups);
        }
        rest = &rest[1..];
    }
}

/// A compiled selector borrows only the query text. Scratch storage is
/// proportional to selector length, independent of the mounted tree size.
#[doc(hidden)]
pub struct Selector<'a>(Vec<Vec<Step<'a>>>);
impl<'a> Selector<'a> {
    pub fn parse(input: &'a str) -> Result<Self, UnsupportedSelector> {
        parse(input).map(Self)
    }
    pub fn matches<T: Tree>(&self, tree: &T, key: &T::Key) -> bool {
        self.0.iter().any(|group| {
            let last = group.len() - 1;
            if !group[last].test.matches(tree, key) {
                return false;
            }
            if last == 0 {
                return true;
            }
            // Walk upward. A descendant combinator can skip an ancestor,
            // a direct-child combinator must consume the very next one.
            let mut active = vec![false; last + 1];
            active[last] = true;
            let mut next = tree.parent(key);
            while let Some(at) = next {
                let mut any = false;
                for i in 1..=last {
                    if !active[i] {
                        continue;
                    }
                    active[i] = !group[i].direct;
                    if group[i - 1].test.matches(tree, at) {
                        if i == 1 {
                            return true;
                        }
                        active[i - 1] = true;
                        any = true;
                    }
                    any |= active[i];
                }
                if !any {
                    break;
                }
                next = tree.parent(at);
            }
            false
        })
    }
}

#[test]
fn rejects_unsupported_queries() {
    for bad in ["", "[", "a,", "div + span", "div >", "::before"] {
        assert!(Selector::parse(bad).is_err(), "{bad}")
    }
}
