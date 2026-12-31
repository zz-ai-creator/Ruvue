//! Decorative generated boxes are layout children, never selector siblings.
use super::*;

pub(super) fn expand(c: &mut Component) {
    let mut generators = Vec::new();
    let mut box_rules = Vec::new();
    let available = template_classes(&c.root);
    let possible = |base: &str| {
        !base.split_whitespace().any(|part| {
            crate::style::selector(part).0.split('.').any(|atom| {
                !atom.is_empty()
                    && !atom.starts_with('@')
                    && !crate::style::matches_atom(&c.root, atom, |name| available.contains(name))
            })
        })
    };
    let mut disclosures = Vec::new();
    let mut progress = false;
    for rule in &mut c.styles {
        // Native parts are painted by the owner. Keep their declarations
        // in a private namespace so they cannot hide or recolor the owner.
        if let Some((base, part @ ("-webkit-scrollbar" | "picker-icon"))) =
            rule.class.rsplit_once("::")
        {
            for d in &mut rule.values {
                d.name = format!("::{part}/{}", d.name);
            }
            rule.class = base.to_owned();
            continue;
        }
        if let Some((base, part)) = rule.class.rsplit_once("::")
            && matches!(
                part,
                "-webkit-progress-bar"
                    | "-webkit-progress-value"
                    | "-moz-progress-bar"
                    | "-ms-fill"
            )
        {
            progress |= possible(base);
            let side = if part == "-webkit-progress-bar" {
                "$progress-track"
            } else {
                "$progress-value"
            };
            rule.class = format!("{base}> @{side}");
            continue;
        }
        if let Some(base) = rule.class.strip_suffix("::details-content") {
            let subject = base.split_whitespace().next_back().unwrap_or_default();
            if possible(base) {
                disclosures.push((crate::style::selector(subject).0.to_owned(), rule.scope));
            }
            rule.class = format!("{base}> @$details-content");
            continue;
        }
        for side in ["before", "after"] {
            let Some(base) = rule.class.strip_suffix(&format!("::{side}")) else {
                continue;
            };
            let subject = base.split_whitespace().next_back().unwrap_or_default();
            let selector = crate::style::selector(subject).0;
            if base != selector
                || rule.css_scope.is_some()
                || rule.starting
                || rule.media.is_some()
                || rule.media_upper.is_some()
                || rule.prefers_dark.is_some()
                || rule.landscape.is_some()
                || !rule.viewport_ranges.empty()
                || rule.reduced_motion.is_some()
                || rule.values.len() != 1
                || rule.values[0].name != "content"
            {
                box_rules.push((selector.to_owned(), side, rule.scope));
            }
            if let Some(d) = rule.values.iter().find(|d| d.name == "content")
                && possible(base)
            {
                generators.push((
                    selector.to_owned(),
                    side,
                    rule.scope,
                    d.byte,
                    d.source.clone(),
                    rule.origin.as_ref().map(|p| p.display().to_string()),
                    rule.declaration_base,
                ));
            }
            rule.class = format!("{base}> @${side}");
        }
    }
    fn disclosure_boxes(n: &mut UiNode, rules: &[(String, Option<usize>)]) {
        for child in &mut n.children {
            disclosure_boxes(child, rules);
        }
        if n.source_tag != "details"
            || !rules.iter().any(|(subject, scope)| {
                scope.is_none_or(|id| n.scopes.contains(&id))
                    && subject.split('.').all(|atom| {
                        // Binding attributes (including open) are projected later.
                        // Only rule out unavailable literal classes at this stage.
                        atom.starts_with('@')
                            || crate::style::matches_atom(n, atom, |name| {
                                n.attributes.iter().any(|a| {
                                    a.name == "class"
                                        && (a.role == Role::Class
                                            || a.value.split_whitespace().any(|v| v == name))
                                })
                            })
                    })
            })
        {
            return;
        }
        let Some(mut gate) = n
            .attributes
            .iter()
            .find(|a| a.name == "rv-disclosure")
            .cloned()
        else {
            return;
        };
        gate.name = "rv-content-open".into();
        gate.spelling = "@[details-content]".into();
        let Some(index) = n
            .children
            .iter()
            .position(|child| child.source_tag == "summary")
        else {
            return;
        };
        n.children.insert(
            index + 1,
            UiNode {
                imported: false,
                source_tag: "$details-content".into(),
                tag: "div".into(),
                component_sites: vec![],
                scopes: n.scopes.clone(),
                flow: ruvue_compiler::Flow::Always,
                byte: n.byte,
                root: false,
                attributes: vec![gate],
                children: vec![],
                inline_children: vec![],
                content: None,
                conditional: false,
                raw_text: None,
                origin: n.origin.clone(),
            },
        );
    }
    if !disclosures.is_empty() {
        disclosure_boxes(&mut c.root, &disclosures);
    }
    fn progress_boxes(n: &mut UiNode) {
        if n.source_tag == "progress" {
            let part = |name: &str, children| UiNode {
                imported: false,
                source_tag: name.into(),
                tag: "div".into(),
                component_sites: vec![],
                scopes: n.scopes.clone(),
                flow: ruvue_compiler::Flow::Always,
                byte: n.byte,
                root: false,
                attributes: vec![],
                children,
                inline_children: vec![],
                content: None,
                conditional: false,
                raw_text: None,
                origin: n.origin.clone(),
            };
            n.children.push(part(
                "$progress-track",
                vec![part("$progress-value", vec![])],
            ));
            return;
        }
        for child in &mut n.children {
            progress_boxes(child);
        }
    }
    if progress {
        progress_boxes(&mut c.root);
    }
    if generators.is_empty() {
        return;
    }
    let mut reported = std::collections::BTreeSet::new();
    #[derive(Default)]
    struct Generated {
        source: String,
        text: String,
        inline: bool,
    }
    fn visit(n: &mut UiNode, candidate: &mut impl FnMut(&UiNode) -> [Option<Generated>; 2]) {
        for child in &mut n.children {
            if child.content.is_none() {
                visit(child, candidate);
            }
        }
        let mut sides = candidate(n);
        // A lone literal/interpolation is wrapped by read_source before
        // expansion. Keep both edges in that same anonymous text item.
        // Insert the suffix first so the original child stays at index 0.
        for (index, side) in [(1, "$after"), (0, "$before")] {
            let Some(Generated {
                source,
                text,
                inline,
            }) = sides[index].take()
            else {
                continue;
            };
            let mut child = UiNode {
                imported: false,
                source_tag: side.into(),
                tag: "div".into(),
                component_sites: vec![],
                scopes: n.scopes.clone(),
                flow: ruvue_compiler::Flow::Always,
                byte: n.byte,
                root: false,
                attributes: vec![],
                children: vec![],
                inline_children: vec![],
                content: None,
                conditional: false,
                raw_text: None,
                origin: n.origin.clone(),
            };
            if inline {
                // Shape simple, unconditional text with the originating
                // sentence. It has no DOM span, even inside another run.
                if text.is_empty() {
                    continue;
                }
                child.source_tag = "$generated".into();
                child.tag.clear();
                child.content = Some(Content::Literal(text));
                if n.tag != "span" {
                    let leaf = &mut n.children[0];
                    if leaf.inline_children.is_empty() {
                        leaf.inline_children = std::mem::take(&mut leaf.children);
                    }
                    let runs = &mut leaf.inline_children;
                    if index == 0 {
                        runs.insert(0, child);
                    } else {
                        runs.push(child);
                    }
                    continue;
                }
            } else if !text.is_empty() {
                let mut literal = child.clone();
                literal.source_tag = "$generated".into();
                literal.tag.clear();
                literal.content = Some(Content::Literal(text));
                child.tag = "text".into();
                child.inline_children.push(literal);
            }
            child.raw_text = Some(source);
            if index == 0 {
                n.children.insert(0, child)
            } else {
                n.children.push(child)
            }
        }
    }
    visit(&mut c.root, &mut |node| {
        let mut sides: [Option<Generated>; 2] = [None, None];
        if node.source_tag.is_empty() {
            return sides;
        }
        let matches = |selector: &str, scope: Option<usize>, dynamic: bool| {
            scope.is_none_or(|s| node.scopes.contains(&s))
                && selector.split('.').all(|a| {
                    crate::style::matches_atom(node, a, |class| {
                        node.attributes.iter().any(|attr| {
                            (attr.role == Role::Literal
                                && attr.name == "class"
                                && attr.value.split_whitespace().any(|name| name == class))
                                || (dynamic
                                    && attr.role == Role::Class
                                    && attr.value.trim().trim_matches(['{', '}']).split(',').any(
                                        |item| {
                                            item.split_once(':')
                                                .is_some_and(|(k, _)| k.trim() == class)
                                        },
                                    ))
                        })
                    })
                })
        };
        for (selector, side, scope, byte, raw, path, base) in &generators {
            if !matches(selector, *scope, true) {
                continue;
            }
            let text = static_content(raw, node);
            let sentence = match node.tag.as_str() {
                "span" => node.children.iter().all(live::inline::phrasing),
                "div" | "button" => {
                    matches!(node.children.as_slice(), [leaf] if leaf.tag == "text" && leaf.source_tag.is_empty())
                }
                _ => false,
            };
            let inline = sentence
                && matches(selector, *scope, false)
                && !box_rules
                    .iter()
                    .any(|(other, s, scope)| s == side && matches(other, *scope, true))
                && !generators.iter().any(|(other, s, scope, _, value, ..)| {
                    s == side && value != raw && matches(other, *scope, true)
                })
                && text.is_some();
            if inline || (matches!(node.tag.as_str(), "div" | "button" | "a")
                || node.tag == "span" && !sentence)
                && node.inline_children.is_empty()
                && node.children.iter().all(|c| {
                    c.content.is_none()
                        || matches!(&c.content, Some(Content::Literal(s)) if s.trim().is_empty())
                })
            {
                let slot = &mut sides[usize::from(*side == "after")];
                if let Some(value) = text {
                    if slot.as_ref().is_none_or(|old| old.source == *raw) {
                        *slot = Some(Generated {source: raw.clone(), text: value, inline});
                    } else {
                        // Competing text payloads require live text replacement.
                        *slot = Some(Generated::default());
                    }
                } else if slot.is_none()
                    && !matches!(raw.as_str(), "none" | "normal" | "initial" | "unset")
                {
                    *slot = Some(Generated::default());
                }
            } else if reported.insert((*byte, *side)) {
                let offset = byte.saturating_sub(*base);
                ruvue_compiler::css_diagnostics::warn(
                    std::path::Path::new(path.as_deref().unwrap_or("<style>")),
                    offset,
                    format!(
                        "skipped declaration: Unsupported Ruvis CSS declaration on {}: content: generated {side} requires a container",
                        node.source_tag
                    ),
                );
            }
        }
        sides
    });
}

// Only constant strings and literal attributes can be materialized before
// mounting. Unresolved values are diagnosed by the normal declaration path.
fn static_content(raw: &str, node: &UiNode) -> Option<String> {
    let mut p = cssparser::Parser::new(raw);
    let text = if let Ok(value) = p.try_parse(|q| q.expect_string_cloned()) {
        value.to_string()
    } else {
        p.expect_function_matching("attr").ok()?;
        let name = p
            .parse_nested_block(|q| -> Result<_, cssparser::ParseError<()>> {
                Ok(q.expect_ident_cloned()?.to_string())
            })
            .ok()?;
        match node.attribute_node(&name) {
            Some(attr) if attr.role == Role::Literal => attr.value.clone(),
            None => String::new(),
            _ => return None,
        }
    };
    p.expect_exhausted().ok()?;
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caption(css: &str) -> UiNode {
        let src = format!(
            r#"<template><window><span class="caption" title="!">A</span></window></template><style scoped>{css}</style>"#
        );
        let mut c = ruvue_compiler::compile(&src, std::path::Path::new(".")).unwrap();
        crate::style::prepare(&mut c.styles);
        expand(&mut c);
        c.root.children.remove(0)
    }

    #[test]
    fn generated_inline_text_keeps_spaces_and_static_attributes_in_order() {
        let span = caption(
            r#".caption::before { content: " "; } .caption::after { content: attr(title); }"#,
        );
        let parts = span
            .children
            .iter()
            .map(|c| match &c.content {
                Some(Content::Literal(text)) => text.as_str(),
                _ => panic!("expected inline text"),
            })
            .collect::<Vec<_>>();
        assert_eq!(parts, [" ", "A", "!"]);
    }

    #[test]
    fn generated_inline_text_does_not_materialize_conditional_or_styled_content() {
        for css in [
            r#".caption:hover::after {content:"!"}"#,
            r#".caption::after {content:"!"} .caption:hover::after {content:none}"#,
            r#".caption::after {content:"!"} .caption::after {display:none}"#,
            r#".caption::after {content:"!"} .caption::after {content:"?"}"#,
            r#"@media (max-width:300px) { .caption::after {content:"!"} }"#,
        ] {
            assert_eq!(caption(css).children.len(), 1, "{css}");
        }
    }
}
