//! Bounded selector subset over one published mount index.
use super::*;
use std::collections::HashSet;

#[derive(Default)]
struct Compound<'a> {
    tag: Option<&'a str>,
    ids: Vec<&'a str>,
    classes: Vec<&'a str>,
    has_id: bool,
}
impl Compound<'_> {
    fn matches(&self, m: &MountedElement) -> bool {
        self.tag.is_none_or(|tag| tag.eq_ignore_ascii_case(&m.tag))
            && (!self.has_id || !m.id.is_empty())
            && self.ids.iter().all(|id| *id == m.id)
            && self
                .classes
                .iter()
                .all(|class| m.classes.iter().any(|c| c == class))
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
            } else if !rest.starts_with(['.', '#', '[']) {
                test.tag = Some(ident(&mut rest)?)
            }
            loop {
                if let Some(tail) = rest.strip_prefix('#') {
                    rest = tail;
                    test.ids.push(ident(&mut rest)?)
                } else if let Some(tail) = rest.strip_prefix('.') {
                    rest = tail;
                    test.classes.push(ident(&mut rest)?)
                } else if let Some(tail) = rest.strip_prefix("[id]") {
                    rest = tail;
                    test.has_id = true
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

fn matching(index: &[MountedElement], groups: Vec<Vec<Step<'_>>>) -> HashSet<u64> {
    let nodes = index.iter().filter(|m| !m.is_alias);
    // Evaluate each prefix in tree order. Multiple matching ancestors must
    // survive a descendant step followed by a child combinator.
    let mut matched = HashSet::new();
    for group in groups {
        let mut previous = HashSet::new();
        for (i, step) in group.iter().enumerate() {
            previous = nodes
                .clone()
                .filter(|m| {
                    step.test.matches(m)
                        && (i == 0
                            || m.parents
                                .iter()
                                .take(if step.direct { 1 } else { usize::MAX })
                                .any(|p| previous.contains(p)))
                })
                .map(|m| m.node.instance)
                .collect();
            if previous.is_empty() {
                break;
            }
        }
        matched.extend(previous);
    }
    matched
}

impl MountedDocument {
    fn select(
        &self,
        selector: &str,
        scope: Option<u64>,
        limit: usize,
    ) -> Result<Vec<ElementRef>, UnsupportedSelector> {
        let groups = parse(selector)?;
        let host = &self.0;
        let state = host.0.lock().unwrap();
        let nodes = state.index.iter().filter(|m| !m.is_alias);
        // Most queries contain no combinator. Avoid materializing a full set
        // for querySelector, particularly when the first node already matches.
        let simple = groups.iter().all(|group| group.len() == 1);
        let predicate: Box<dyn Fn(&MountedElement) -> bool + '_> = if simple {
            Box::new(move |m| groups.iter().any(|g| g[0].test.matches(m)))
        } else {
            let hits = matching(&state.index, groups);
            Box::new(move |m| hits.contains(&m.node.instance))
        };
        Ok(nodes
            .filter(|m| scope.is_none_or(|id| m.parents.contains(&id)) && predicate(m))
            .take(limit)
            .map(|m| ElementRef {
                host: host.clone(),
                id: m.id.clone(),
                instance: m.node.instance,
            })
            .collect())
    }
    pub fn query_selector(
        &self,
        selector: &str,
    ) -> Result<Option<ElementRef>, UnsupportedSelector> {
        Ok(self.select(selector, None, 1)?.pop())
    }
    pub fn query_selector_all(
        &self,
        selector: &str,
    ) -> Result<Vec<ElementRef>, UnsupportedSelector> {
        self.select(selector, None, usize::MAX)
    }
}

impl ElementRef {
    pub fn query_selector_all(
        &self,
        selector: &str,
    ) -> Result<Vec<ElementRef>, UnsupportedSelector> {
        MountedDocument(self.host.clone()).select(selector, Some(self.instance), usize::MAX)
    }
    pub fn query_selector(
        &self,
        selector: &str,
    ) -> Result<Option<ElementRef>, UnsupportedSelector> {
        Ok(MountedDocument(self.host.clone())
            .select(selector, Some(self.instance), 1)?
            .pop())
    }
    pub fn matches(&self, selector: &str) -> Result<bool, UnsupportedSelector> {
        let groups = parse(selector)?;
        let state = self.host.0.lock().unwrap();
        Ok(matching(&state.index, groups).contains(&self.instance))
    }
    pub fn closest(&self, selector: &str) -> Result<Option<ElementRef>, UnsupportedSelector> {
        let groups = parse(selector)?;
        let state = self.host.0.lock().unwrap();
        let Some(node) = state
            .index
            .iter()
            .find(|m| m.node.instance == self.instance)
        else {
            return Ok(None);
        };
        let hits = matching(&state.index, groups);
        let Some(instance) = std::iter::once(&self.instance)
            .chain(node.parents.iter())
            .find(|id| hits.contains(id))
        else {
            return Ok(None);
        };
        Ok(state
            .index
            .iter()
            .find(|m| !m.is_alias && m.node.instance == *instance)
            .map(|m| ElementRef {
                host: self.host.clone(),
                id: m.id.clone(),
                instance: *instance,
            }))
    }
    pub fn parent_element(&self) -> Option<ElementRef> {
        let state = self.host.0.lock().unwrap();
        let node = state
            .index
            .iter()
            .find(|m| m.node.instance == self.instance)?;
        let parent = *node.parents.first()?;
        let m = state
            .index
            .iter()
            .find(|m| !m.is_alias && m.node.instance == parent)?;
        Some(ElementRef {
            host: self.host.clone(),
            id: m.id.clone(),
            instance: parent,
        })
    }
}
