//! Native choice controls lower to the same role, binding and popup contracts
//! available to component authors. HTML literals are serialized as data.
use super::*;
use ruvue_compiler::{Attribute, Setup};
use serde_json::json;

type ResultAt<T> = Result<T, (usize, String)>;

fn attr(key: &str, value: impl Into<String>, at: usize) -> Attribute {
    let (role, name) = match key.as_bytes()[0] {
        b'@' => (Role::Event, &key[1..]),
        b':' => (Role::Binding, &key[1..]),
        _ if key == "v-model" => (Role::Model, ""),
        _ => (Role::Literal, key),
    };
    Attribute {
        name: name.into(),
        spelling: key.into(),
        value: value.into(),
        byte: at,
        role,
    }
}
fn take(n: &mut UiNode, key: &str) -> Option<Attribute> {
    n.attributes
        .iter()
        .position(|a| a.name == key || a.spelling == key)
        .map(|i| n.attributes.remove(i))
}
fn literal(n: &mut UiNode, key: &str) -> ResultAt<Option<String>> {
    match take(n, key) {
        Some(a) if a.role != Role::Literal => Err((a.byte, format!("Expected literal {key}"))),
        a => Ok(a.map(|v| v.value)),
    }
}
fn class(n: &mut UiNode, value: &str) {
    if let Some(a) = n
        .attributes
        .iter_mut()
        .find(|a| a.name == "class" && a.role == Role::Literal)
    {
        a.value = format!("{value} {}", a.value)
    } else {
        n.attributes.push(attr("class", value, n.byte))
    }
}
fn element(tag: &str, at: usize) -> UiNode {
    UiNode {
        inline_children: vec![],
        tag: tag.into(),
        component_sites: vec![],
        scopes: vec![0],
        imported: false,
        source_tag: tag.into(),
        flow: Flow::Always,
        byte: at,
        root: false,
        attributes: vec![],
        children: vec![],
        raw_text: None,
        origin: None,
        conditional: false,
        content: None,
    }
}
fn role(n: &mut UiNode, role: &str) -> ResultAt<()> {
    let role = if role == "checkbox" && n.attribute("role") == Some("switch") {
        "switch"
    } else {
        role
    };
    if let Some(a) = take(n, "role") {
        if a.role != Role::Literal || a.value != role {
            return Err((a.byte, format!("Expected role={role}")));
        }
        n.attributes.push(selector_input(&a));
    }
    // Keep authored ARIA values distinct from the native defaults created below.
    let authored = n
        .attributes
        .iter()
        .filter(|a| {
            a.role == Role::Literal
                && (a.name == "aria-required"
                    || n.source_tag == "progress"
                        && matches!(a.name.as_str(), "aria-valuemax" | "aria-valuenow"))
        })
        .map(selector_input)
        .collect::<Vec<_>>();
    n.attributes.extend(authored);
    n.tag = "div".into();
    n.attributes.push(attr("role", role, n.byte));
    // Preserve required independently from aria-required. The former
    // participates in validity, both contribute to accessible semantics.
    Ok(())
}
fn model(n: &mut UiNode, setup: &Setup, ty: ValueType) -> ResultAt<String> {
    let a = take(n, "v-model").ok_or_else(|| (n.byte, "Missing choice model".to_owned()))?;
    if !name(&a.value)
        || !setup
            .interface
            .properties
            .get(&a.value)
            .is_some_and(|p| p.ty == ty && matches!(p.access, Access::Private | Access::Model))
    {
        return Err((a.byte, format!("Expected writable {ty:?} v-model")));
    }
    if n.imported || n.tag != "select" {
        n.attributes.push(attr(":$choice", &a.value, a.byte));
    }
    Ok(a.value)
}
fn selection_events(n: &UiNode) -> bool {
    n.attributes.iter().any(|a| {
        matches!(a.role, Role::NativeListener | Role::Event)
            && ruvue_view::event_binding::choice_notification(&a.name)
    })
}
fn selection_binding(n: &mut UiNode, selection: [String; 3]) {
    let mut a = attr("$selection", json!(selection).to_string(), n.byte);
    a.role = Role::DefaultAction;
    n.attributes.push(a);
}
fn range_input(n: &mut UiNode) -> ResultAt<()> {
    role(n, "slider")?;
    class(n, "rvRangeDefault");
    for (name, target) in [
        ("min", "aria-valuemin"),
        ("max", "aria-valuemax"),
        ("value", "aria-valuenow"),
        ("step", "$range-step"),
    ] {
        if let Some(a) = take(n, name) {
            if a.role == Role::Literal {
                n.attributes.push(selector_input(&a));
            }
            let key = if a.role == Role::Binding {
                format!(":{target}")
            } else {
                target.into()
            };
            n.attributes.push(attr(&key, a.value, a.byte));
        }
    }
    Ok(())
}
fn progress(n: &mut UiNode) -> ResultAt<()> {
    let at = n.byte;
    if n.children
        .iter()
        .any(|c| !matches!(&c.content, Some(Content::Literal(_))))
    {
        return Err((at, "Progress fallback accepts plain text".into()));
    }
    n.children.clear();
    role(n, "progressbar")?;
    class(n, "rvProgressDefault");
    for (key, target) in [("value", "aria-valuenow"), ("max", "aria-valuemax")] {
        if let Some(a) = take(n, key) {
            if a.role == Role::Literal {
                n.attributes.push(selector_input(&a));
            }
            let name = if a.role == Role::Binding {
                format!(":{target}")
            } else {
                target.into()
            };
            n.attributes.push(attr(&name, a.value, a.byte))
        } else if key == "max" {
            n.attributes.push(attr(target, "1", at));
        }
    }
    Ok(())
}
type OptionRow = (UiNode, String, String, bool);
fn reset_action(n: &mut UiNode, id: String) {
    let mut binding = attr("$reset", id, n.byte);
    binding.role = Role::DefaultAction;
    n.attributes.push(binding);
}
fn option_rows(n: &mut UiNode) -> ResultAt<(Vec<OptionRow>, Option<usize>)> {
    let at = n.byte;
    let _ = literal(n, "name")?;
    if n.attributes
        .iter()
        .any(|a| matches!(a.name.as_str(), "multiple" | "size"))
    {
        return Err((at, "Only single-choice select is supported".into()));
    }
    let mut options = vec![];
    let mut default = None;

    let mut values = BTreeSet::new();

    for mut option in std::mem::take(&mut n.children) {
        if matches!(&option.content,Some(Content::Literal(s)) if s.trim().is_empty()) {
            continue;
        }
        if option.imported || option.tag != "option" || !matches!(option.flow, Flow::Always) {
            return Err((option.byte, "Use static option children in select".into()));
        }
        let label = match option.children.as_slice() {
            [c] if let Some(Content::Literal(v)) = &c.content => {
                v.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
            }
            [] => String::new(),
            _ => return Err((option.byte, "Expected plain option text".into())),
        };
        let value = literal(&mut option, "value")?.unwrap_or_else(|| label.clone());
        if !values.insert(value.clone()) {
            return Err((option.byte, "Duplicate option value".into()));
        }
        if literal(&mut option, "selected")?.is_some() {
            default = Some(options.len());
        }
        let disabled = option.attribute("disabled").is_some();
        if option
            .attributes
            .iter()
            .any(|a| a.name == "disabled" && a.role != Role::Literal)
        {
            return Err((option.byte, "Expected static option disabled state".into()));
        }

        options.push((option, value, label, disabled));
    }
    if options.is_empty() {
        return Err((at, "Expected at least one option".into()));
    }
    let default = default.or_else(|| options.iter().position(|o| !o.3));
    Ok((options, default))
}
pub(super) fn native_styles(c: &mut Component) {
    if c.root.descendants().iter().any(|n| {
        !n.imported && matches!(n.tag.as_str(), "progress" | "select")
            || matches!(n.attribute("type"), Some("checkbox" | "radio" | "range"))
    }) || c.rust.as_ref().is_some_and(|m| !m.modules.is_empty())
    {
        let defaults = ruvue_css::parse(include_str!("choices.css"), 0).unwrap();
        c.styles.splice(
            0..0,
            defaults.into_iter().map(|mut rule| {
                rule.scope = None;
                rule.default_rule = true;
                rule
            }),
        );
    }
}
fn choice_popup(n: &mut UiNode, open: &str, shown: &str, count: usize) -> UiNode {
    let at = n.byte;
    n.attributes.push(attr(":aria-valuetext", shown, at));
    let mut text = element("text", at);
    text.source_tag = "$select-value".into();
    text.attributes.push(attr(":text", shown, at));
    n.children.push(text);
    let mut popup = element("dialog", at);
    popup.attributes = vec![
        attr("v-model", open, at),
        attr("popover", "auto", at),
        attr("width", "100%", at),
        attr("height", format!("{}px", count * 28), at),
        attr("class", "rvOptionListDefault", at),
    ];
    popup
}
fn prepare_option(option: &mut UiNode, label: String) -> ResultAt<()> {
    let pos = option.byte;
    role(option, "option")?;
    class(option, "rvOptionDefault");
    if !option
        .attributes
        .iter()
        .any(|a| matches!(a.name.as_str(), "aria-label" | "accessible-label"))
    {
        option.attributes.push(attr("accessible-label", label, pos));
    }
    Ok(())
}
pub(super) fn native_controls(c: &mut Component) -> ResultAt<()> {
    fn visit(
        n: &mut UiNode,
        setup: &mut Setup,
        m: &mut ruvue_compiler::rust::Module,
        inherited: bool,
    ) -> ResultAt<()> {
        let inherited = inherited || selection_events(n);
        let mut out = Vec::new();
        for mut child in std::mem::take(&mut n.children) {
            let at = child.byte;
            match if child.imported {
                ""
            } else {
                child.tag.as_str()
            } {
                "input" if child.attribute("type") == Some("range") => range_input(&mut child)?,
                "progress" => progress(&mut child)?,
                "option" => return Err((at, "Place option inside select".into())),
                "select" => {
                    let (rows, default) = option_rows(&mut child)?;
                    let bound = take(&mut child, ":value");
                    let controlled = bound.is_some();
                    let field = if let Some(a) = bound {
                        if child.attributes.iter().any(|a| a.role == Role::Model) {
                            return Err((at, "Use one select value source".into()));
                        }
                        a.value
                    } else {
                        model(&mut child, setup, ValueType::String)?
                    };
                    let routed = inherited || selection_events(&child);
                    let data = rows
                        .iter()
                        .map(|(_, v, l, d)| (v.clone(), l.clone(), *d))
                        .collect();
                    let b = m
                        .select_bindings(
                            setup,
                            &field,
                            data,
                            default,
                            (
                                routed || controlled,
                                child.attribute("$entryName").is_some(),
                                controlled,
                            ),
                            at,
                        )
                        .map_err(|e| (e.offset, e.message))?;
                    child.attributes.push(attr(":$choice", &b.validity, at));
                    if let Some(entry) = b.entry
                        && let Some(a) = child
                            .attributes
                            .iter_mut()
                            .find(|a| a.name == "$entryValue")
                    {
                        a.value = entry;
                    }
                    reset_action(&mut child, b.reset);
                    if let Some(s) = b.selection {
                        selection_binding(&mut child, s);
                    }
                    role(&mut child, "combobox")?;
                    class(&mut child, "rvSelectDefault");
                    for (key, id) in b.events {
                        if child
                            .attributes
                            .iter()
                            .any(|a| a.name == key && a.role != Role::NativeListener)
                        {
                            return Err((at, format!("Reserved select event {key}")));
                        }
                        child.attributes.push(attr(&format!("@{key}"), id, at));
                    }
                    child.attributes.push(attr(":aria-expanded", &b.open, at));
                    let mut popup = choice_popup(&mut child, &b.open, &b.shown, rows.len());
                    let mut dismiss = attr("@close", b.close, at);
                    dismiss.role = Role::DefaultAction;
                    popup.attributes.push(dismiss);
                    for ((mut option, _, label, _), (selected, click)) in
                        rows.into_iter().zip(b.options)
                    {
                        prepare_option(&mut option, label)?;
                        option
                            .attributes
                            .push(attr(":aria-selected", selected, option.byte));
                        option.attributes.push(attr("@click", click, option.byte));
                        popup.children.push(option);
                    }
                    out.push(child);
                    out.push(popup);
                    continue;
                }
                _ => visit(&mut child, setup, m, inherited)?,
            }
            out.push(child)
        }
        n.children = out;
        Ok(())
    }
    if let Some(m) = &mut c.rust {
        visit(&mut c.root, &mut c.setup, m, false)?;
    } else {
        fn static_progress(node: &mut UiNode) -> ResultAt<()> {
            if !node.imported && node.tag == "progress" {
                return progress(node);
            }
            for child in &mut node.children {
                static_progress(child)?;
            }
            Ok(())
        }
        static_progress(&mut c.root)?;
    }
    Ok(())
}
/// Keep the authored tree and selectors intact. The first summary is an
/// activatable disclosure, while the remaining children keep their state.
pub(super) fn disclosures(c: &mut Component) -> ResultAt<()> {
    fn visit(
        n: &mut UiNode,
        setup: &mut Setup,
        module: &mut Option<ruvue_compiler::rust::Module>,
        in_list: bool,
    ) -> ResultAt<()> {
        let in_list = in_list
            || matches!(n.flow, ruvue_compiler::Flow::For { .. })
            || n.attributes.iter().any(|a| a.spelling == "v-for");
        if !n.imported && n.source_tag == "details" {
            let at = n.byte;
            if in_list {
                return Err((at, "Repeated details need keyed disclosure state".into()));
            }
            if n.attributes.iter().any(|a| a.name == "name") {
                return Err((at, "Grouped details are not supported".into()));
            }
            if n.children.iter().any(|child| {
                child
                    .raw_text
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty())
            }) {
                return Err((
                    at,
                    "Place details body text inside a content element".into(),
                ));
            }
            let initial = literal(n, "open")?.is_some();
            let mut elements = n
                .children
                .iter_mut()
                .filter(|child| !child.source_tag.is_empty());
            let summary = elements
                .next()
                .filter(|child| !child.imported && child.source_tag == "summary")
                .ok_or((at, "details requires a leading summary".into()))?;
            if summary.attributes.iter().any(|a| {
                a.name == "aria-expanded" || (a.name == "click" && a.role != Role::NativeListener)
            }) {
                return Err((
                    summary.byte,
                    "summary owns activation and expanded state".into(),
                ));
            }
            let open = if let Some(m) = module {
                let (open, toggle) = m.disclosure_bindings(setup, initial);
                summary.attributes.push(attr("@click", toggle, at));
                open
            } else {
                return Err((at, "Interactive disclosures require a Rust root".into()));
            };
            summary.attributes.push(attr(":aria-expanded", &open, at));
            n.attributes.push(attr(":rv-disclosure", &open, at));
            for child in elements {
                if !child.imported && child.source_tag == "summary" {
                    return Err((child.byte, "Use a single summary inside details".into()));
                }
                // Keep disclosure suppression independent of author visibility.
                let mut gate = attr(":rv-content-open", &open, at);
                gate.spelling = "@[details-content]".into();
                child.attributes.push(gate);
            }
        }
        for child in &mut n.children {
            if !child.imported && child.source_tag == "summary" && n.source_tag != "details" {
                return Err((child.byte, "Place summary inside details".into()));
            }
            visit(child, setup, module, in_list)?;
        }
        Ok(())
    }
    visit(&mut c.root, &mut c.setup, &mut c.rust, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prepared(body: &str) -> Component {
        let src = format!(
            r#"<script lang="rust">#[derive(Default)] struct State {{ selected:String, other:String }}</script><template><window width="320px" height="180px">{body}</window></template>"#
        );
        let mut c = ruvue_compiler::compile(&src, std::path::Path::new(".")).unwrap();
        super::super::form::entries(&mut c.root);
        ruvue_compiler::lower_component_bindings(&mut c, |_| None).unwrap();
        c
    }

    #[test]
    fn component_root_inputs_use_the_same_choice_lowering_as_children() {
        for role_name in ["switch", "radio", "slider"] {
            let mut c = prepared(r#"<input aria-label="Root"/>"#);
            let node = &mut c.root.children[0];
            role(node, role_name).unwrap();
            assert_eq!(node.source_tag, "input");
            assert_eq!(node.tag, "div");
            assert_eq!(node.attribute("role"), Some(role_name));
        }
    }

    #[test]
    fn radio_names_are_local_to_forms_and_values_are_not_identities() {
        let c = prepared(
            r#"<form><input type="radio" name="g" value="a" v-model="selected"/><input type="radio" name="g" value="b" v-model="selected"/></form><form><input type="radio" name="g" value="a" v-model="other"/></form>"#,
        );
        let first = &c.root.children[0].children;
        let other = &c.root.children[1].children[0];
        assert_eq!(first[0].attribute("$entryName"), Some("g"));
        assert_eq!(first[1].attribute("$entryValue"), Some("b"));
        assert_eq!(
            first[0].attribute("$entryValue"),
            other.attribute("$entryValue")
        );
        assert_ne!(first[0].byte, other.byte);
    }

    #[test]
    fn select_reset_uses_last_selected_or_first_enabled_option() {
        for (options, expected) in [
            ("<option disabled>A</option><option>B</option>", Some(1)),
            (
                "<option selected>A</option><option selected disabled>B</option>",
                Some(1),
            ),
            ("<option disabled>A</option>", None),
            (
                "<option value=''>Choose</option><option>B</option>",
                Some(0),
            ),
        ] {
            let mut c = prepared(&format!("<select>{options}</select>"));
            let (_, default) = option_rows(&mut c.root.children[0]).unwrap();
            assert_eq!(default, expected, "{options}");
        }
    }

    #[test]
    fn root_select_keeps_its_options_until_component_expansion() {
        let mut c = prepared(
            r#"<select :value="selected"><option>First</option><option>Last</option></select>"#,
        );
        native_controls(&mut c).unwrap();
        assert_eq!(c.root.children[0].source_tag, "select");
        let popup = &c.root.children[1];

        assert_eq!(popup.tag, "dialog");
        assert_eq!(popup.children.len(), 2);
        assert!(popup.children.iter().all(|n| n.source_tag == "option"));
    }

    #[test]
    fn single_select_resolves_default_option_and_preserves_source_tags() {
        let mut c = prepared(
            r#"<select :value="selected"><option disabled>Locked</option><option>First</option><option selected>Last</option></select><progress/>"#,
        );
        assert_eq!(
            option_rows(&mut c.root.children[0].clone()).unwrap().1,
            Some(2)
        );
        native_controls(&mut c).unwrap();

        let nodes = &c.root.children;
        assert_eq!(nodes[0].source_tag, "select");
        assert_eq!(nodes[1].tag, "dialog");
        assert_eq!(nodes[1].children[1].source_tag, "option");
        assert_eq!(nodes[2].attribute("aria-valuemax"), Some("1"));
        assert_eq!(nodes[2].attribute("aria-valuenow"), None);
    }

    #[test]
    fn reject_unsupported_or_ambiguous_options() {
        for (body, message) in [
            ("<option>One</option>", "Place option"),
            (
                "<select multiple><option>One</option></select>",
                "single-choice",
            ),
            (
                "<select><option>A</option><option>A</option></select>",
                "Duplicate option",
            ),
        ] {
            let mut c = prepared(body);
            let (_, error) = native_controls(&mut c).unwrap_err();
            assert!(error.contains(message), "{error}");
        }
    }

    #[test]
    fn absent_ancestor_class_does_not_project_disclosure_content() {
        for (class, expected) in [("other", false), ("group", true)] {
            let src = format!(
                r#"<script lang="rust">type State=i32;</script><template><window><div class="{class}"><details>
                <summary>Toggle</summary><button>Child</button>
                </details></div></window></template>
                <style>.group details[open]::details-content {{ padding:10px }}</style>"#
            );
            let mut c = ruvue_compiler::compile(&src, std::path::Path::new(".")).unwrap();
            disclosures(&mut c).unwrap();
            crate::emit::generated::expand(&mut c);
            let details = &c.root.children[0].children[0];
            assert_eq!(
                details
                    .children
                    .iter()
                    .any(|n| n.source_tag == "$details-content"),
                expected
            );
        }
    }
}
