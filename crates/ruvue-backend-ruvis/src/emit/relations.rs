//! Resolve relative selectors to template sources and runtime dependency bits.
//! Bits 0..12 are interaction, 13..20 are local classes in the live lookup.
use super::*;
use crate::style::branches;
use ruvue_css::StyleRule;
#[derive(PartialEq, Serialize)]
pub(super) struct Query {
    kind: usize,
    dependency: usize,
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
    if matches!(q.kind, 13 | 14 | 18..=29) {
        return branches(&q.source, ',')
            .skip(3)
            .any(|filter| matches_source(node, filter, q.scope, possible));
    }
    if matches!(q.kind,5..=14|18..=29) {
        return true;
    }
    matches_source(node, &q.source, q.scope, possible)
}
fn bound_test<'a>(node: &'a UiNode, atom: &str) -> Option<(&'a str, [bool; 2])> {
    crate::style::boolean_selector(node, atom.strip_prefix("@[")?.strip_suffix(']')?)
}
fn matches_source(node: &UiNode, source: &str, scope: Option<usize>, possible: bool) -> bool {
    if scope.is_some_and(|scope| !node.scopes.contains(&scope)) {
        return false;
    }
    branches(source, '&').all(|atom| {
        if let Some(("@not", args)) = crate::style::alternatives(atom) {
            // Static matches disqualify the source permanently. Dynamic
            // class and interaction exclusions are checked on projection.
            return !branches(args, ',').any(|part| {
                if let Some((_, values)) = bound_test(node, part) {
                    values == [true, true]
                } else if !part.starts_with('@') {
                    class(node, part)
                } else {
                    !part.starts_with("@state(")
                        && crate::style::matches_atom(node, part, |_| false)
                }
            });
        }
        if matches!(
            atom,
            "@hover" | "@active" | "@focus" | "@focus-visible" | "@focus-within" | "@disabled"
        ) {
            return true;
        }
        if atom == "@empty" {
            return true;
        }
        if matches!(atom, "@valid" | "@invalid" | "@required" | "@optional") {
            let requirement = matches!(atom, "@required" | "@optional");
            return match node.source_tag.as_str() {
                "input" => match node.attribute("role").or_else(|| node.attribute("type")) {
                    Some("radio" | "url") => requirement,
                    _ => true,
                },
                "textarea" => true,
                "select" => requirement,
                _ => false,
            };
        }
        if atom == "@placeholder-shown" {
            // The placeholder binding has moved to the live link by now.
            // Only projection knows whether this editor actually has a hint.
            return crate::elements::is_editor(node);
        }
        if atom == "@indeterminate" {
            return node.source_tag == "progress" && node.attribute("value").is_none()
                || node.source_tag == "input"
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
fn collect_atoms<'a>(atom: &'a str, out: &mut Vec<&'a str>) {
    if let Some(path) = atom.strip_prefix("@via(").and_then(|s| s.strip_suffix(')')) {
        out.push(atom);
        for segment in crate::style::branches(path, '/') {
            for item in crate::style::branches(segment.trim_end_matches('>'), '&') {
                collect_atoms(item, out);
            }
        }
    } else if let Some((_, args)) = crate::style::alternatives(atom) {
        for branch in crate::style::branches(args, ',') {
            for part in crate::style::branches(branch, '&') {
                collect_atoms(part, out);
            }
        }
    } else {
        out.push(atom);
    }
}
fn normalize(source: &str) -> String {
    branches(source, ',')
        .map(|filter| {
            filter
                .split('&')
                .map(|a| {
                    a.strip_prefix("@where(")
                        .and_then(|s| s.strip_suffix(')'))
                        .unwrap_or(a)
                })
                .collect::<Vec<_>>()
                .join("&")
        })
        .collect::<Vec<_>>()
        .join(",")
        .replace('\u{1f}', ":")
}
fn intern(queries: &mut Vec<Query>, q: Query, byte: usize) -> Result<usize, (usize, String)> {
    Ok(if let Some(i) = queries.iter().position(|v| *v == q) {
        i
    } else {
        if queries.len() == 10 {
            return Err((
                byte,
                "At most ten distinct live relationship predicates".into(),
            ));
        }
        queries.push(q);
        queries.len() - 1
    })
}
fn bind_chain(
    root: &UiNode,
    byte: usize,
    scope: Option<usize>,
    path: &str,
    queries: &mut Vec<Query>,
) -> Result<String, (usize, String)> {
    let mut links = Vec::new();
    for step in branches(path, '/') {
        let kind = step
            .split(',')
            .next()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|kind| (18..=29).contains(kind))
            .ok_or_else(|| (byte, "Invalid relative path".into()))?;
        let q = Query {
            kind,
            dependency: 0,
            source: normalize(&step.replacen(",*,", ",1,", 1)),
            scope,
        };
        if !available(root, &q) {
            return Ok(format!("@absent(@chain({path}))"));
        }
        links.push(q);
    }
    let mut index = None;
    for mut link in links.into_iter().rev() {
        if let Some(id) = index {
            link.dependency = 1usize << (21 + id);
        }
        index = Some(intern(queries, link, byte)?);
    }
    Ok(format!("@rel{}(@chain({path}))", index.unwrap()))
}
type Bound = Result<(Vec<StyleRule>, Vec<Query>), (usize, String)>;
pub(super) fn bind(root: &UiNode, rules: &[StyleRule]) -> Bound {
    let possible = template_classes(root);
    let mut queries = vec![];
    let mut bound = vec![];
    let mut auxiliary = std::collections::BTreeSet::new();
    for rule in rules {
        let mut r = rule.clone();
        // Unreachable rules must not consume one of the live predicate slots.
        if rule
            .class
            .split_whitespace()
            .chain(
                rule.css_scope
                    .iter()
                    .flat_map(|bounds| bounds.root.split_whitespace()),
            )
            .any(|part| {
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
        if !rule.class.contains('(') {
            bound.push(r);
            continue;
        }
        let mut resolved = String::with_capacity(rule.class.len());
        for (index, part) in rule.class.split_whitespace().enumerate() {
            // A relative selector shares the scope of its subject. The same
            // atom can occur on both sides of :deep(), with different scopes.
            let scope = rule
                .scope
                .filter(|_| rule.local_prefix.is_none_or(|n| index < n));
            let mut compound = part.to_owned();
            let mut atoms = Vec::new();
            for atom in crate::style::selector(part).0.split('.') {
                collect_atoms(atom, &mut atoms);
            }
            for atom in atoms {
                let Some((op, arg)) = atom.split_once('(') else {
                    continue;
                };
                if op == "@chain" {
                    let replacement = bind_chain(
                        root,
                        rule.byte,
                        scope,
                        arg.strip_suffix(')').unwrap_or_default(),
                        &mut queries,
                    )?;
                    compound = compound.replace(atom, &replacement);
                    continue;
                }
                let kind = match op {
                    "@position" => {
                        let mut values = branches(arg.strip_suffix(')').unwrap_or_default(), ',');
                        let kind = values.next().and_then(|v| v.parse::<usize>().ok());
                        if !matches!(kind, Some(5..=14 | 18..=29))
                            || !(0..2)
                                .all(|_| values.next().is_some_and(|v| v.parse::<i32>().is_ok()))
                            || if matches!(kind, Some(13 | 14 | 18..=29)) {
                                !(1..=64).contains(&values.count())
                            } else {
                                values.next().is_some()
                            }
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
                    "@next" => 16,
                    "@later" => 17,
                    _ => continue,
                };
                let source = arg.strip_suffix(')').unwrap_or(arg);
                if matches!(kind, 3 | 4)
                    && let Some(args) = source
                        .strip_prefix("@not(")
                        .and_then(|s| s.strip_suffix(')'))
                    && let Some((prefix, rank)) = args.split_once("@rank(")
                {
                    let axis = rank
                        .strip_suffix(",0,1)")
                        .and_then(|s| s.parse::<usize>().ok())
                        .filter(|v| (5..=8).contains(v))
                        .ok_or_else(|| (r.byte, "Invalid negated sibling rank".into()))?;
                    // Not (class AND first) = not class OR rank >= 2.
                    // Both branches retain the full authored specificity.
                    let mut alternatives = Vec::new();
                    if let Some(name) = prefix.strip_suffix('&') {
                        let q = Query {
                            kind,
                            dependency: 0,
                            source: format!("@not({name})"),
                            scope,
                        };
                        if available(root, &q) {
                            let id = intern(&mut queries, q, r.byte)?;
                            alternatives.push(format!("@rel{id}({source})"));
                        }
                    }
                    let rank = Query {
                        kind: axis,
                        dependency: 0,
                        source: format!("{axis},1,2"),
                        scope: None,
                    };
                    let dependency = 1usize << (21 + intern(&mut queries, rank, r.byte)?);
                    let q = Query {
                        kind,
                        dependency,
                        source: "@*".into(),
                        scope,
                    };
                    let id = intern(&mut queries, q, r.byte)?;
                    alternatives.push(format!("@rel{id}({source})"));
                    compound = compound.replace(atom, &format!("@is({})", alternatives.join(",")));
                    continue;
                }
                let mut dependency = None;
                let mut own = Vec::new();
                for part in branches(source, '&') {
                    if matches!(kind, 1 | 2)
                        && let Some(rank) = part
                            .strip_prefix("@rank(")
                            .and_then(|s| s.strip_suffix(')'))
                    {
                        let axis = rank.split(',').next().and_then(|s| s.parse().ok());
                        if !matches!(axis, Some(13 | 14)) || dependency.is_some() {
                            return Err((r.byte, "Invalid filtered relative ordinal".into()));
                        }
                        dependency = Some(Query {
                            kind: axis.unwrap(),
                            dependency: 0,
                            source: normalize(rank),
                            scope,
                        });
                    } else if matches!(kind, 1 | 2)
                        && let Some((op @ ("@prev" | "@earlier"), arg)) = part.split_once('(')
                    {
                        dependency = Some(Query {
                            kind: if op == "@prev" { 3 } else { 4 },
                            dependency: 0,
                            source: arg.trim_end_matches(')').to_owned(),
                            scope,
                        });
                    } else if matches!(kind, 3 | 4)
                        && let Some(rank) = part
                            .strip_prefix("@rank(")
                            .and_then(|s| s.strip_suffix(')'))
                    {
                        // Project the ordinal on the source, before propagating its sibling bit.
                        let mut args = rank.split(',');
                        let axis = args.next().and_then(|s| s.parse().ok());
                        if !matches!(axis, Some(5..=10))
                            || !(0..2)
                                .all(|_| args.next().is_some_and(|s| s.parse::<i32>().is_ok()))
                            || args.next().is_some()
                            || dependency.is_some()
                        {
                            return Err((r.byte, "Invalid sibling ordinal".into()));
                        }
                        dependency = Some(Query {
                            kind: axis.unwrap(),
                            dependency: 0,
                            source: rank.to_owned(),
                            scope: None,
                        });
                    } else if matches!(kind, 3 | 4)
                        && let Some((op @ ("@has" | "@child"), arg)) = part.split_once('(')
                    {
                        dependency = Some(Query {
                            kind: if op == "@has" { 1 } else { 2 },
                            dependency: 0,
                            source: normalize(arg.strip_suffix(')').unwrap_or(arg)),
                            scope,
                        });
                    } else {
                        own.push(part);
                    }
                }
                let mut q = Query {
                    kind,
                    dependency: 0,
                    source: if own.is_empty() {
                        "@*".to_string()
                    } else {
                        normalize(&own.join("&"))
                    },
                    scope: if (5..=12).contains(&kind) {
                        None
                    } else {
                        scope
                    },
                };
                if !available(root, &q)
                    || dependency
                        .as_ref()
                        .is_some_and(|inner| !available(root, inner))
                {
                    // An impossible branch is false. Its siblings can still match,
                    // and inside :not() that false result must be inverted.
                    compound = compound.replace(atom, &format!("@absent({source})"));
                    continue;
                }
                if let Some(inner) = dependency {
                    q.dependency = 1 << (21 + intern(&mut queries, inner, r.byte)?);
                }
                let id = intern(&mut queries, q, r.byte)?;
                compound = compound.replace(atom, &format!("@rel{id}({source})"));
            }
            if index != 0 {
                resolved.push(' ');
            }
            resolved.push_str(&compound);
        }
        r.class = resolved;
        // Reuse ordinary path propagation, including expiration of direct
        // edges. An empty rule records a prefix without contributing values.
        if r.class.contains("@via(") {
            let mut atoms = Vec::new();
            for part in r.class.split_whitespace() {
                for atom in crate::style::selector(part).0.split('.') {
                    collect_atoms(atom, &mut atoms);
                }
            }
            for atom in atoms {
                if let Some(path) = crate::style::logical_path(atom)
                    && auxiliary.insert((
                        r.scope,
                        r.local_prefix,
                        r.css_scope.clone(),
                        path.clone(),
                    ))
                {
                    let mut tracker = r.clone();
                    tracker.class = format!("{path} @*");
                    tracker.scope_boundary = None;
                    tracker.values.clear();
                    bound.push(tracker);
                }
            }
        }
        bound.push(r);
    }
    Ok((bound, queries))
}
pub(super) fn collect_tests<'a>(
    node: &'a UiNode,
    test: &str,
    keys: &mut std::collections::BTreeSet<&'a str>,
) {
    for part in test.split('[').skip(1) {
        if let Some((attr, _)) = part.split_once(']')
            && let Some((key, [off, on])) = crate::style::boolean_selector(node, attr)
            && off != on
        {
            keys.insert(key);
        }
    }
}

// A node may supply :has() or sibling evidence without matching any
// declaration itself. Its bound attributes still need local variant bits.
pub(super) fn collect_predicates<'a>(
    node: &'a UiNode,
    queries: &[Query],
    keys: &mut std::collections::BTreeSet<&'a str>,
) {
    for q in queries {
        if matches!(q.kind, 13 | 14 | 18..=29) {
            for filter in branches(&q.source, ',').skip(3) {
                if matches_source(node, filter, q.scope, true) {
                    collect_tests(node, filter, keys);
                }
            }
        } else if source(node, q, true) {
            collect_tests(node, &q.source, keys);
        }
    }
}

pub(super) fn sources(
    node: &UiNode,
    queries: &[Query],
    local: &[(&str, String)],
) -> Vec<[usize; 4]> {
    let mut rows = Vec::new();
    for (index, q) in queries.iter().enumerate() {
        if !source(node, q, true) {
            continue;
        }
        let bit = 1usize << (21 + index);
        if matches!(q.kind,5..=14|18..=29) {
            let mut args = branches(&q.source, ',').skip(1);
            let mut coefficient = || args.next().unwrap().parse::<i32>().unwrap() as u32 as usize;
            rows.push([bit, q.kind, coefficient(), coefficient()]);
            if q.dependency != 0 {
                rows.push([bit, 30, q.dependency, 0]);
            }
            if matches!(q.kind, 13 | 14 | 18..=29) {
                // Several alternatives may match one element. The runtime ORs them before counting.
                for filter in args {
                    if matches_source(node, filter, q.scope, true)
                        && let Some(row) = condition(node, local, bit, 15, filter)
                        && !rows.contains(&row)
                    {
                        rows.push(row);
                    }
                }
            }
        } else if let Some(row) = condition(node, local, bit, q.kind, &q.source) {
            rows.push(row);
            if q.dependency != 0 {
                rows.push([bit, 30, q.dependency, 0]);
            }
        }
    }
    rows
}
fn condition(
    node: &UiNode,
    local: &[(&str, String)],
    bit: usize,
    kind: usize,
    source: &str,
) -> Option<[usize; 4]> {
    let mut required = 0;
    for atom in branches(source, '&').filter(|s| !s.starts_with('@') && !class(node, s)) {
        required |= 1usize << (13 + local.iter().position(|(name, _)| *name == atom)?);
    }
    let bound_mask = |atom: &str, negative: bool| -> Option<usize> {
        let Some((key, [off, on])) = bound_test(node, atom) else {
            return Some(0);
        };
        if off == on {
            return Some(0);
        }
        let index = local.iter().position(|(name, _)| *name == key)?;
        Some(1usize << (index + if on != negative { 13 } else { 0 }))
    };
    let flag = |atom: &str| match atom {
        "@required" => 1 << 21,
        "@optional" => 1 << 22,
        "@valid" => 1 << 23,
        "@invalid" => 1 << 24,
        "@checked" => 1,
        "@indeterminate" => 2,
        "@placeholder-shown" => 256,
        "@empty" => 1 << 18,
        "@hover" => 4,
        "@active" => 8,
        "@focus-visible" => 16,
        "@disabled" => 32,
        // Candidate selection accepts controls before their disabled
        // binding is projected. Require the actual flag at match time.
        "@[disabled]"
            if matches!(
                node.source_tag.as_str(),
                "button" | "input" | "textarea" | "select"
            ) =>
        {
            32
        }
        "@focus-within" => 64,
        "@focus" => 128,
        _ => 0,
    };
    let mut flags = 0;
    for atom in branches(source, '&') {
        if let Some(("@not", args)) = crate::style::alternatives(atom) {
            for part in branches(args, ',') {
                required |= bound_mask(part, true)?;
                if let Some(name) = part
                    .strip_prefix("@state(")
                    .and_then(|s| s.strip_suffix(')'))
                {
                    let test = format!("@{name}");
                    if matches_source(node, &test, None, true) {
                        flags |= if name == "empty" {
                            1 << 19
                        } else {
                            let state = flag(&test);
                            state << if state >= 1 << 21 { 4 } else { 9 }
                        };
                    }
                } else if let Some(index) = local.iter().position(|(name, _)| *name == part) {
                    required |= 1 << index;
                }
            }
        } else {
            required |= bound_mask(atom, false)?;
            flags |= flag(atom);
        }
    }

    if flags & (0xff << 21) != 0 && node.attribute("type") == Some("email") {
        flags |= 1 << 29;
    }
    Some([bit, kind, flags, required])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boolean_evidence_without_a_local_declaration() {
        let mut root = scoped_list();
        let node = &mut root.children[0].children[0];
        let attr = &mut node.attributes[0];
        attr.role = Role::SelectorBool;
        attr.name = "aria-invalid".into();
        attr.spelling = ":aria-invalid".into();
        attr.value = "state.invalid".into();
        let queries = [Query {
            kind: 1,
            dependency: 0,
            scope: None,
            source: "@[aria-invalid]&@not(@[aria-invalid=false])".into(),
        }];
        let mut keys = std::collections::BTreeSet::new();
        collect_predicates(node, &queries, &mut keys);
        assert_eq!(keys.into_iter().collect::<Vec<_>>(), [":aria-invalid"]);
        assert_eq!(
            sources(node, &queries, &[(":aria-invalid", "state.invalid".into())]),
            [[1 << 21, 1, 0, 1 << 13]]
        );
    }

    fn scoped_list() -> UiNode {
        let doc = ruvue_compiler::compile(
            r#"<template><ul class="group"><li><div class="flag"/></li></ul></template>"#,
            std::path::Path::new("."),
        )
        .unwrap();
        let mut root = doc
            .root
            .descendants()
            .into_iter()
            .find(|node| node.attribute("class") == Some("group"))
            .unwrap()
            .clone();
        root.scopes = vec![7];
        let item = &mut root.children[0];
        item.scopes = vec![8];
        let flag = &mut item.children[0];
        flag.scopes = vec![9];
        let class = flag
            .attributes
            .iter_mut()
            .find(|a| a.name == "class")
            .unwrap();
        class.role = Role::Class;
        class.value = "{ flag: leaving }".into();
        root
    }

    fn resolve(root: &UiNode, selector: &str) -> (StyleRule, Vec<Query>) {
        let mut rules = ruvue_css::parse(&format!("{selector} {{ opacity: 0; }}"), 0).unwrap();
        assert_eq!(rules.len(), 1);
        rules[0].scope = Some(7);
        let (mut rules, queries) = bind(root, &rules).unwrap();
        (rules.pop().unwrap(), queries)
    }

    #[test]
    fn deep_child_predicate_reads_the_descendant_local_class_bit() {
        let root = scoped_list();
        let item = &root.children[0];
        let flag = &item.children[0];
        let (deep, queries) = resolve(&root, ".group > :deep(li:has(> .flag))");
        assert_eq!(deep.local_prefix, Some(1));
        assert_eq!(deep.class, "group> @li.@rel0(flag)");
        assert_eq!(queries.len(), 1);
        assert_eq!(queries[0].scope, None);
        assert!(sources(item, &queries, &[]).is_empty());
        assert!(sources(flag, &queries, &[]).is_empty());
        assert_eq!(
            sources(flag, &queries, &[("flag", "leaving".into())]),
            [[1 << 21, 2, 0, 1 << 13]]
        );

        let (local, queries) = resolve(&root, ".group > li:has(> .flag)");
        assert!(local.class.contains("@absent(flag)"));
        assert!(queries.is_empty());
        let (missing, queries) = resolve(&root, ".group > :deep(li:has(> .missing))");
        assert!(missing.class.contains("@absent(missing)"));
        assert!(queries.is_empty());
    }

    #[test]
    fn deep_does_not_unbind_a_matching_local_predicate() {
        let mut root = scoped_list();
        let selector = ".group:has(> .flag) > :deep(li:has(> .flag))";
        let (rule, queries) = resolve(&root, selector);
        assert_eq!(rule.class, "group.@absent(flag)> @li.@rel0(flag)");
        assert_eq!(queries.len(), 1);

        root.children[0].children[0].scopes.push(7);
        let (rule, queries) = resolve(&root, selector);
        assert_eq!(rule.class, "group.@rel0(flag)> @li.@rel1(flag)");
        assert_eq!(queries.len(), 2);
        assert_eq!(queries[0].scope, Some(7));
        assert_eq!(queries[1].scope, None);
    }

    #[test]
    fn deep_chains_escape_only_inside_the_subject() {
        let root = scoped_list();
        let (deep, queries) = resolve(&root, ".group :deep(div:has(> li > .flag))");
        assert!(deep.class.contains("@rel1(@chain("));
        assert_eq!(queries.len(), 2);
        assert!(queries.iter().all(|q| q.scope.is_none()));
        assert_eq!(queries[1].dependency, 1 << 21);
        let (local, queries) = resolve(&root, ".group div:has(> li > .flag)");
        assert!(local.class.contains("@absent(@chain("));
        assert!(queries.is_empty());
    }
}
