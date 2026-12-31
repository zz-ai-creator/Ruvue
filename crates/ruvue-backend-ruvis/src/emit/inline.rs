//! Normalize HTML phrasing content into a single shaped leaf per paragraph.
use super::*;

const HEADINGS: [&str; 6] = ["h1", "h2", "h3", "h4", "h5", "h6"];

fn anonymous(at: usize, conditional: bool, children: Vec<UiNode>) -> UiNode {
    UiNode {
        imported: false,
        component_sites: vec![],
        scopes: vec![0],
        source_tag: String::new(),
        tag: "text".into(),
        inline_children: children,
        flow: Flow::Always,
        byte: at,
        attributes: vec![],
        conditional,
        root: false,
        content: None,
        raw_text: None,
        origin: None,
        children: vec![],
    }
}
fn span_container(n: &UiNode) -> bool {
    n.tag == "span" && n.children.iter().any(|child| !phrasing(child))
}

pub(in crate::emit) fn phrasing(c: &UiNode) -> bool {
    c.content.is_some()
        || c.tag == "br"
        || (c.tag == "span" && !span_container(c))
        || (c.tag == "text" && c.attributes.is_empty() && matches!(c.flow, Flow::Always))
}

pub(super) fn prepare(
    n: &mut UiNode,
    link: &mut Link,
    display_rules: &[ruvue_css::StyleRule],
    binding: &impl Fn(&str, usize) -> Result<String, Diagnostic>,
    error: &impl Fn(usize, String) -> Diagnostic,
) -> Result<(), Diagnostic> {
    // Decoration is not authored content. Keep it out of line grouping so
    // whitespace between spans still follows the container's display mode.
    let before = n
        .children
        .first()
        .is_some_and(|c| c.source_tag == "$before")
        .then(|| n.children.remove(0));
    let after = n
        .children
        .last()
        .is_some_and(|c| c.source_tag == "$after")
        .then(|| n.children.pop().unwrap());
    let explicit_runs = n
        .children
        .iter()
        .any(|c| matches!(c.tag.as_str(), "span" | "br"));
    // A flex or grid item has its own text metrics. Do not flatten it into the
    // parent's shaped run before the normal style pass sees its selector.
    let span_box = n.tag == "span" && explicit_runs;
    if span_box {
        n.tag = "div".into();
    }
    let mixed = matches!(n.tag.as_str(), "div" | "button" | "label" | "a")
        && n.children.iter().any(|c| c.content.is_some());
    let layout_items = (explicit_runs || mixed)
        && matches!(n.tag.as_str(), "div" | "button" | "label" | "a")
        && {
            let rules = display_rules.iter().collect::<Vec<_>>();
            crate::style::Style::lower(n, &rules, None, &[], 0, 0.).is_ok_and(|s| {
                if matches!(
                    s.layout.get("display").map(String::as_str),
                    Some("Display::Flex" | "Display::Grid")
                ) {
                    return true;
                }
                // Preserve the boxes of explicitly inline siblings. Keep mixed
                // sentences in one shaping run, including their inter-word spaces.
                s.block_container()
                    && n.children.iter().all(|c| {
                        // Template indentation between elements does not form
                        // an item. Preserve an authored space on the same line.
                        c.tag == "span"
                            || matches!(&c.content, Some(Content::Literal(v))
                                if v.contains(['\n', '\r']) && v.bytes().all(|b| b.is_ascii_whitespace()))
                    })
                    && rules.iter().any(|r| {
                        r.values
                            .iter()
                            .any(|d| d.source.trim().eq_ignore_ascii_case("inline"))
                    })
                    && n.children.iter().any(|c| {
                        if c.tag != "span" {
                            return false;
                        }
                        // Probe the box form, since unlowered span runs intentionally
                        // reject box declarations. Selector matching uses source_tag.
                        let mut leaf = c.clone();
                        leaf.tag = "text".into();
                        crate::style::Style::lower(&leaf, &rules, Some(&s), &[], 0, 0.)
                            .is_ok_and(|span| span.inline_text)
                    })
            })
        };
    // Keep the source span for selector matching, but give an explicit
    // flex or grid container its own layout box before shaping its child spans.
    if span_box && !layout_items {
        n.tag = "span".into();
    }
    if span_container(n) {
        n.tag = "div".into();
    }
    let tag = n.tag.as_str();
    if tag == "hr" {
        if !n.children.is_empty() {
            return Err(error(n.byte, "hr must be empty".into()));
        }
        n.tag = "div".into();
        return Ok(());
    }
    let paragraph = tag == "p" || HEADINGS.contains(&tag);
    let anchor = tag == "a";
    if anchor {
        n.attributes
            .retain(|a| !(a.name == "role" && a.role == Role::Literal && a.value == "link"));
        let mut targets = n.attributes.iter().filter(|a| a.name == "href");
        let href = targets
            .next()
            .filter(|_| targets.next().is_none())
            .ok_or_else(|| {
                error(
                    n.byte,
                    "An anchor requires a literal href or a binding".into(),
                )
            })?;
        match href.role {
            Role::Literal => {
                link.href = Some(href.value.clone());
                for a in &mut n.attributes {
                    if a.name == "href" {
                        a.role = Role::Selector;
                    }
                }
            }
            Role::Binding => {
                let present = n
                    .attributes
                    .iter()
                    .find(|a| a.name == "$href-present")
                    .map(|a| binding(&a.value, a.byte))
                    .transpose()?;
                link.href_field = Some((binding(&href.value, href.byte)?, present));
                n.attributes
                    .retain(|a| !matches!(a.name.as_str(), "href" | "$href-present"));
            }
            _ => return Err(error(n.byte, "Invalid href".into())),
        }
    }
    // With block siblings, explicit runs can be independent text leaves.
    // Never silently split a raw sentence around a control.
    // A single span can own the entire shaped leaf, including its line
    // metrics. Keep mixed sentences together for shaping and wrapping.
    let lone_span = tag == "div" && explicit_runs && {
        let mut items = n
            .children
            .iter()
            .filter(|c| !matches!(&c.content, Some(Content::Literal(s)) if s.trim().is_empty()));
        items
            .next()
            .is_some_and(|c| c.tag == "span" && !c.children.is_empty())
            && items.next().is_none()
    };
    let separate = layout_items
        || lone_span
        || (tag == "div" || tag == "label" && explicit_runs)
            && n.children.iter().any(|c| !phrasing(c));
    if layout_items && mixed {
        // CSS Flexbox / Grid: consecutive text nodes form one anonymous item.
        // Keep inter-word spaces within it, discard whitespace-only items.
        let mut children = std::mem::take(&mut n.children).into_iter().peekable();
        while let Some(child) = children.next() {
            if child.content.is_none() {
                n.children.push(child);
                continue;
            }
            let mut run = vec![child];
            while let Some(next) = children.next_if(|c| c.content.is_some()) {
                run.push(next);
            }
            if !run
                .iter()
                .all(|c| matches!(&c.content,Some(Content::Literal(v)) if v.trim().is_empty()))
            {
                n.children
                    .push(anonymous(run[0].byte, run[0].conditional, run));
            }
        }
    } else if separate || mixed && !explicit_runs && !anchor {
        n.children
            .retain(|c| !matches!(&c.content,Some(Content::Literal(v)) if v.trim().is_empty()));
        if let Some(run) = n.children.iter().find(|c| c.content.is_some()) {
            return Err(error(
                run.byte,
                "Mixed inline content with controls requires explicit text children".into(),
            ));
        }
    }
    if anchor && layout_items {
        n.tag = "div".into();
    } else if paragraph
        || anchor
        || !separate && matches!(tag, "div" | "button" | "label") && explicit_runs
    {
        if let Some(c) = n.children.iter().find(|c| !phrasing(c)) {
            if span_container(c) {
                return Err(error(
                    c.byte,
                    "Inline runs cannot contain independent controls in this text context".into(),
                ));
            }
            return Err(error(c.byte, "Mixed inline content requires text, span or br. Put other controls in a separate block.".into()));
        }
        let children = std::mem::take(&mut n.children);
        if !children.is_empty() {
            n.children.push(anonymous(n.byte, n.conditional, children));
        }
        if paragraph || anchor {
            n.tag = "div".into();
        }
    } else if tag == "span" {
        n.inline_children = std::mem::take(&mut n.children);
        n.tag = "text".into();
    } else if tag == "br" {
        if !n.children.is_empty() {
            return Err(error(n.byte, "br must be empty".into()));
        }
        let mut br = anonymous(n.byte, n.conditional, vec![]);
        br.tag = "br".into();
        n.inline_children.push(br);
        n.tag = "text".into();
    }
    if let Some(child) = before {
        n.children.insert(0, child);
    }
    n.children.extend(after);
    if !n.inline_children.is_empty()
        || n.tag == "text" && ruvue_compiler::elements::layout_tag(&n.source_tag) == "span"
    {
        for c in n.inline_children.iter().flat_map(UiNode::descendants) {
            if !phrasing(c)
                || c.attributes.iter().any(|a| {
                    if c.tag == "span"
                        && a.name == "id"
                        && matches!(a.role, Role::Binding | Role::Literal)
                    {
                        return false;
                    }
                    c.tag != "span"
                        || (!matches!(a.name.as_str(), "class" | "lang")
                            && !ruvue_compiler::elements::metadata_attribute(
                                &c.source_tag,
                                &a.name,
                            ))
                        || a.role != Role::Literal
                })
            {
                return Err(error(
                    c.byte,
                    "Inline runs support text, br and nested spans with static classes and language tags".into(),
                ));
            }
            match &c.content {
                Some(Content::Literal(v)) => {
                    let kind = if c.source_tag == "$generated" { 3 } else { 0 };
                    link.runs.push((kind, v.clone()));
                }
                Some(Content::Interpolation(v)) => link.runs.push((1, binding(v, c.byte)?)),
                None if c.tag == "br" => {
                    if !c.children.is_empty() {
                        return Err(error(c.byte, "br must be empty".into()));
                    }
                    link.runs.push((2, String::new()));
                }
                _ => {}
            }
        }
        // Span boundaries belong to the logical document, not the shaping
        // engine. A one-based parent index disambiguates adjacent empty spans.
        fn spans(
            n: &UiNode,
            parent: u32,
            cursor: &mut u32,
            link: &mut Link,
            binding: &impl Fn(&str, usize) -> Result<String, Diagnostic>,
        ) -> Result<(), Diagnostic> {
            let slot = if n.tag == "span" {
                let a = n.attributes.iter().find(|a| a.name == "id");
                let bound = a.is_some_and(|a| a.role == Role::Binding);
                let id = match a {
                    Some(a) if bound => binding(&a.value, a.byte)?,
                    Some(a) => a.value.clone(),
                    None => String::new(),
                };
                let classes = n
                    .attributes
                    .iter()
                    .filter(|a| a.name == "class")
                    .map(|a| a.value.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                link.run_ids.push((*cursor, 0, bound, id, parent, classes));
                Some(link.run_ids.len() as u32)
            } else {
                None
            };
            if n.content.is_some() || n.tag == "br" {
                *cursor += 1;
            }
            for child in &n.children {
                spans(child, slot.unwrap_or(parent), cursor, link, binding)?;
            }
            if let Some(index) = slot {
                let item = &mut link.run_ids[index as usize - 1];
                item.1 = *cursor - item.0;
            }
            Ok(())
        }
        let mut cursor = 0;
        for child in &n.inline_children {
            spans(child, 0, &mut cursor, link, binding)?;
        }
        // The runtime joins interpolation values before measuring the text.
        n.attributes.push(ruvue_compiler::Attribute {
            name: "text".into(),
            spelling: "text".into(),
            role: Role::Literal,
            value: String::new(),
            byte: n.byte,
        });
    }
    Ok(())
}

pub(super) fn semantics(
    n: &UiNode,
    link: &mut Link,
    header_scope: Option<&str>,
) -> Result<bool, String> {
    let role = match n.source_tag.as_str() {
        "nav" => "navigation",
        "ol" | "ul" => "list",
        "table" => "table",
        "tr" => "row",
        "td" => "cell",
        "th" => match header_scope {
            Some("row") => "rowheader",
            Some("col") | None => "columnheader",
            _ => return Err("Expected th scope=col or row".into()),
        },
        "li" => "listitem",
        "fieldset" => "group",
        "hr" => "separator",
        "a" => "link",
        tag if HEADINGS.contains(&tag) => tag,
        _ => return Ok(false),
    };
    if matches!(
        (n.source_tag.as_str(), link.role.as_deref()),
        ("a", Some("menuitem"))
            | ("ul", None | Some("list" | "listbox"))
            | ("li", None | Some("listitem" | "option"))
    ) {
        link.role.get_or_insert_with(|| role.into());
        return Ok(true);
    }
    if link
        .role
        .as_deref()
        .is_some_and(|explicit| explicit != role)
        || (!matches!(role, "link" | "columnheader" | "rowheader") && link.click.is_some())
    {
        return Err(format!("Unexpected role or activation on {}", n.source_tag));
    }
    link.role = Some(role.into());
    Ok(true)
}

pub(super) fn emit_runs(out: &mut String, node: &StaticNode, link: &Link) {
    out.push_str("run_styles:&[");
    if !link.runs.is_empty() || node.live_styles.iter().any(|s| !s.runs.is_empty()) {
        for style in node.live_styles.iter() {
            out.push_str("&[");
            for (
                size,
                weight,
                color,
                alpha,
                italic,
                underline,
                (families, background, strike, overline),
                (spacing, features, axes),
                (language, paragraph),
            ) in &style.runs
            {
                write!(out,"({size:?},{weight},{color},{alpha},{italic},{underline},(&{families:?},{background:?},{strike},{overline}),({spacing:?},&{features:?},&{axes:?}),({language:?},{paragraph:?})),").unwrap();
            }
            out.push_str("],");
        }
    }
    out.push_str("],");
}

pub(super) fn install(out: &mut String, links: &[Link], shared: bool, styled: bool) {
    if shared
        || links.iter().any(|l| {
            l.href.is_some()
                || l.href_field.is_some()
                || l.role.as_deref().is_some_and(|r| HEADINGS.contains(&r))
        })
    {
        *out = out.replace(
            "// @document_roles",
            r#"
                            Some("h1") => Role::Heading(1),
                            Some("h2") => Role::Heading(2),
                            Some("h3") => Role::Heading(3),
                            Some("h4") => Role::Heading(4),
                            Some("h5") => Role::Heading(5),
                            Some("h6") => Role::Heading(6),
                            Some("link") => Role::Link,
        "#,
        );
    }
    if shared || styled || links.iter().any(|l| !l.runs.is_empty()) {
        *out = out.replace("// @set_text_runs", include_str!("inline.inc"));
    }
}
