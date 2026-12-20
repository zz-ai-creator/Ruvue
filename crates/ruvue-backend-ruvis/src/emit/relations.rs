//! Resolve relative selectors to template sources and runtime dependency bits.
//! Bits 0..12 are interaction, 13..20 are local classes in the live lookup.
use super::*;
use ruvue_compiler::StyleRule;
#[derive(PartialEq)]
pub(super) struct Query {
    kind: usize,
    source: String,
    scope: Option<usize>,
}
fn class(node: &UiNode, name: &str) -> bool {
    node.attributes.iter().any(|a| {
        a.role == Role::Literal
            && a.name == "class"
            && a.value.split_whitespace().any(|c| c == name)
    })
}
fn source(node: &UiNode, q: &Query, possible: bool) -> bool {
    if q.kind >= 5 {
        return true;
    }
    if q.scope.is_some_and(|scope| !node.scopes.contains(&scope)) {
        return false;
    }
    q.source.split('&').all(|atom| {
        if matches!(
            atom,
            "@hover" | "@active" | "@focus" | "@focus-visible" | "@focus-within" | "@disabled"
        ) {
            return true;
        }
        if atom == "@indeterminate" {
            return node.source_tag == "input"
                && (node.attribute("type") == Some("checkbox")
                    || node.attribute("role") == Some("checkbox"));
        }
        if atom == "@checked" {
            return node.source_tag == "input"
                && (matches!(node.attribute("type"), Some("checkbox" | "radio"))
                    || matches!(node.attribute("role"), Some("checkbox" | "radio")));
        }
        crate::style::matches_atom(node, atom, |name| {
            class(node, name)
                || possible
                    && node.attributes.iter().any(|a| {
                        a.role == Role::Class
                            && a.value.trim_matches(['{', '}']).split(',').any(|pair| {
                                pair.split_once(':').is_some_and(|(k, _)| k.trim() == name)
                            })
                    })
        })
    })
}
fn available(node: &UiNode, q: &Query) -> bool {
    source(node, q, true)
        || node
            .children
            .iter()
            .filter(|c| c.content.is_none())
            .any(|c| available(c, q))
}
type Bound = Result<(Vec<StyleRule>, Vec<Query>), (usize, String)>;
pub(super) fn bind(root: &UiNode, rules: &[StyleRule]) -> Bound {
    let possible = template_classes(root);
    let mut queries = vec![];
    let mut bound = vec![];
    'rules: for rule in rules {
        let mut r = rule.clone();
        // Unreachable rules must not consume one of the live predicate slots.
        if rule.class.contains("@position(")
            && rule.class.split_whitespace().any(|part| {
                crate::style::selector(part).0.split('.').any(|atom| {
                    !atom.is_empty()
                        && !atom.starts_with('@')
                        && !crate::style::matches_atom(root, atom, |name| possible.contains(name))
                })
            })
        {
            bound.push(r);
            continue;
        }
        for part in rule.class.split_whitespace() {
            for atom in part.trim_end_matches('>').split('.') {
                let Some((op, arg)) = atom.split_once('(') else {
                    continue;
                };
                let kind = match op {
                    "@position" => {
                        let mut values = arg.strip_suffix(')').unwrap_or_default().split(',');
                        let kind = values.next().and_then(|v| v.parse::<usize>().ok());
                        if !matches!(kind, Some(5..=12))
                            || !(0..2)
                                .all(|_| values.next().is_some_and(|v| v.parse::<i32>().is_ok()))
                            || values.next().is_some()
                        {
                            return Err((r.byte, "Invalid structural selector".into()));
                        }
                        kind.unwrap()
                    }
                    "@self" => 0,
                    "@has" => 1,
                    "@child" => 2,
                    "@prev" => 3,
                    "@earlier" => 4,
                    _ => continue,
                };
                let source = arg.trim_end_matches(')');
                let q = Query {
                    kind,
                    source: source.to_string(),
                    scope: if kind >= 5 { None } else { rule.scope },
                };
                if !available(root, &q) {
                    continue 'rules;
                }
                let id = if let Some(i) = queries.iter().position(|v| *v == q) {
                    i
                } else {
                    if queries.len() == 10 {
                        return Err((
                            r.byte,
                            "At most ten distinct live relationship predicates".into(),
                        ));
                    }
                    queries.push(q);
                    queries.len() - 1
                };
                r.class = r.class.replace(atom, &format!("@rel{id}({source})"));
            }
        }
        bound.push(r);
    }
    Ok((bound, queries))
}
pub(super) fn sources(
    node: &UiNode,
    queries: &[Query],
    local: &[(&str, String)],
) -> Vec<[usize; 4]> {
    queries
        .iter()
        .enumerate()
        .filter_map(|(index, q)| {
            if !source(node, q, true) {
                return None;
            }
            if q.kind >= 5 {
                let mut args = q
                    .source
                    .split(',')
                    .skip(1)
                    .map(|s| s.parse::<i32>().expect("compiled coefficient") as u32 as usize);
                return Some([
                    1usize << (21 + index),
                    q.kind,
                    args.next().unwrap(),
                    args.next().unwrap(),
                ]);
            }
            let mut required = 0;
            for atom in q
                .source
                .split('&')
                .filter(|s| !s.starts_with('@') && !class(node, s))
            {
                required |= 1usize << (13 + local.iter().position(|(name, _)| *name == atom)?);
            }
            Some([
                1usize << (21 + index),
                q.kind,
                q.source.split('&').fold(0, |flags, atom| {
                    flags
                        | match atom {
                            "@checked" => 1,
                            "@indeterminate" => 2,
                            "@hover" => 4,
                            "@active" => 8,
                            "@focus-visible" => 16,
                            "@disabled" => 32,
                            "@focus-within" => 64,
                            "@focus" => 128,
                            _ => 0,
                        }
                }),
                required,
            ])
        })
        .collect()
}
