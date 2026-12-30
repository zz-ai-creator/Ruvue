//! Decorative generated boxes are layout children, never selector siblings.
use super::*;

pub(super) fn expand(c: &mut Component) {
    let mut generators = Vec::new();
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
            if let Some(d) = rule.values.iter().find(|d| d.name == "content")
                && possible(base)
            {
                let subject = base.split_whitespace().next_back().unwrap_or_default();
                generators.push((
                    crate::style::selector(subject).0.to_owned(),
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
    fn visit(n: &mut UiNode, candidate: &mut impl FnMut(&UiNode) -> [Option<(String, String)>; 2]) {
        for child in &mut n.children {
            if child.content.is_none() {
                visit(child, candidate);
            }
        }
        let mut sides = candidate(n);
        for (index, side) in ["$before", "$after"].into_iter().enumerate() {
            let Some((source, text)) = sides[index].take() else {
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
            if !text.is_empty() {
                let mut literal = child.clone();
                literal.source_tag.clear();
                literal.tag.clear();
                literal.content = Some(Content::Literal(text));
                child.tag = "text".into();
                child.children.push(literal);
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
        let mut sides: [Option<(String, String)>; 2] = [None, None];
        if node.source_tag.is_empty() {
            return sides;
        }
        for (selector, side, scope, byte, raw, path, base) in &generators {
            if scope.is_some_and(|s| !node.scopes.contains(&s)) {
                continue;
            }
            if !selector.split('.').all(|a| {
                crate::style::matches_atom(node, a, |class| {
                    node.attributes.iter().any(|attr| {
                        (attr.role == Role::Literal
                            && attr.name == "class"
                            && attr.value.split_whitespace().any(|name| name == class))
                            || (attr.role == Role::Class
                                && attr.value.trim().trim_matches(['{', '}']).split(',').any(
                                    |item| {
                                        item.split_once(':').is_some_and(|(k, _)| k.trim() == class)
                                    },
                                ))
                    })
                })
            }) {
                continue;
            }
            if matches!(node.tag.as_str(), "div" | "button" | "a")
                && node.inline_children.is_empty()
                && node.children.iter().all(|c| {
                    c.content.is_none()
                        || matches!(&c.content, Some(Content::Literal(s)) if s.trim().is_empty())
                })
            {
                let slot = &mut sides[usize::from(*side == "after")];
                let text = static_content(raw, node);
                if let Some(value) = text {
                    if slot.as_ref().is_none_or(|(old, _)| old == raw) {
                        *slot = Some((raw.clone(), value));
                    } else {
                        // Competing text payloads require live text replacement.
                        *slot = Some((String::new(), String::new()));
                    }
                } else if slot.is_none()
                    && !matches!(raw.as_str(), "none" | "normal" | "initial" | "unset")
                {
                    *slot = Some((String::new(), String::new()));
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
