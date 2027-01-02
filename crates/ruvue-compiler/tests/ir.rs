use ruvue_compiler::*;
use ruvue_css::Measure;
use std::path::Path;

struct Count;
impl Backend for Count {
    type Output = usize;
    type Failure = std::convert::Infallible;
    fn lower(self, component: Component) -> std::result::Result<usize, Self::Failure> {
        Ok(component
            .root
            .descendants()
            .iter()
            .filter(|n| !n.tag.is_empty())
            .count())
    }
}

#[test]
fn portable_component() {
    let src = r#"<script lang="rust">
struct Props { label: String }
struct Models { active: bool }
enum Emit { UpdateActive(bool), Done(String,i32) }
fn toggle(models: &Models) -> Emit { Emit::UpdateActive(!models.active) }
</script>
<template><Column class="panel"><slot/><Toggle v-model="active" @click="toggle"/><text v-if="active">{{ label }}</text></Column></template>
<style scoped>.panel{display:flex;gap:4px 8px;padding:1px 2px; color:var(--accent);}</style>"#;
    let ir = compile(src, Path::new(".")).unwrap();
    assert!(ir.interface.slot);
    assert_eq!(
        ir.interface.binding("active", true, 0).unwrap(),
        &ValueType::Bool
    );
    assert!(ir.interface.binding("label", true, 0).is_err());
    assert!(ir.interface.properties["label"].required);
    assert_eq!(
        ir.interface.event("done", 0).unwrap(),
        [ValueType::String, ValueType::Int]
    );
    assert!(
        ir.interface
            .model_source("active", "string", "x", 0)
            .is_err()
    );
    assert!(
        ir.interface
            .model_source("label", "string", "x", 0)
            .is_err()
    );
    assert_eq!(ir.styles[0].values[1].value, Measure::Px(4.0));
    assert_eq!(ir.styles[0].values[2].value, Measure::Px(8.0));
    assert_eq!(
        ir.styles[0].values.last().unwrap().value,
        Measure::Token("accent".into())
    );
    assert_eq!(ir.links[0].ty, Some(ValueType::Bool));
    assert_eq!(ir.links[1].arguments, Some(vec![]));
    assert_eq!(ir.links[3].ty, Some(ValueType::String));
    assert_eq!(ir.links[1].byte, src.find("@click").unwrap());
    assert_eq!(Count.lower(ir), Ok(4));
}
#[test]
fn directives_and_errors() {
    let src = "<template><Box><Item v-for='(x, i) in items'/></Box></template>";
    let ir = compile(src, Path::new(".")).unwrap();
    assert!(
        matches!(&ir.root.children[0].flow,Flow::For{item,index:Some(i),source} if item=="x" && i=="i" && source=="items")
    );
    let of = compile(&src.replace(" in ", " of "), Path::new(".")).unwrap();
    assert!(
        matches!(&of.root.children[0].flow,Flow::For{item,index:Some(i),source} if item=="x" && i=="i" && source=="items")
    );
    for bad in [
        src.replace("v-for", "v-if='ok' v-for"),
        src.replace(" in ", " from "),
        src.replace("x, i", "x, x"),
    ] {
        assert!(compile(&bad, Path::new(".")).is_err());
    }
}

#[test]
fn script_languages_are_rejected_at_the_component_boundary() {
    for attrs in [
        "setup",
        "setup lang='ts'",
        "setup lang='js'",
        "lang='javascript'",
    ] {
        let src = format!("<script {attrs}>const n=1</script><template></template>");
        let dir = std::path::Path::new(".");
        let e = compile_with_resolver(&src, dir, &Resolver::standalone(dir))
            .err()
            .unwrap();
        assert!(e.message.contains("Only <script"), "{e:?}");
        assert_eq!(e.offset, src.find("const n").unwrap());
    }
}

#[test]
fn examples_without_backend() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    for file in [
        "counter/Rust",
        "settings/Settings",
        "people/Rust",
        "motion/App",
        "rust-tasks/App",
        "browser-defaults/App",
        "rust-counter/Counter",
    ] {
        let path = dir.join(format!("{file}.rv"));
        let ui = ruvue_compiler::compile_entry(
            &std::fs::read_to_string(&path).unwrap(),
            path.parent().unwrap(),
        )
        .unwrap();
        assert_eq!(ui.root.tag, "$document");
    }
}

#[test]
fn built_in_aliases_do_not_rewrite_component_props_or_case_sensitive_values() {
    let c = compile(
        r#"<template><div>
      <Label className="Keep" readOnly="Original" ariaLabel="Preserve"/>
      <label htmlFor="UserID" className="Contact">Email</label>
      <input TYPE="EMAIL" ID="UserID" data-Status="Ready" ariaLabel="Email" readOnly="READONLY"/>
      <figure><figcaption>Photo</figcaption></figure>
    </div></template>"#,
        Path::new("."),
    )
    .unwrap();
    let child = |name: &str| c.root.children.iter().find(|n| n.tag == name).unwrap();
    assert_eq!(child("Label").attribute("className"), Some("Keep"));
    assert_eq!(child("Label").attribute("readOnly"), Some("Original"));
    assert_eq!(child("Label").attribute("ariaLabel"), Some("Preserve"));
    assert_eq!(child("label").attribute("for"), Some("UserID"));
    assert_eq!(child("label").attribute("class"), Some("Contact"));
    assert_eq!(child("input").attribute("type"), Some("email"));
    assert_eq!(child("input").attribute("id"), Some("UserID"));
    assert_eq!(child("input").attribute("data-status"), Some("Ready"));
    assert_eq!(child("input").attribute("readonly"), Some("readonly"));
    assert_eq!(child("figure").source_tag, "figure");
    assert_eq!(elements::layout_tag(&child("figure").source_tag), "div");
}

#[test]
fn bound_data_state_selectors_keep_each_equality_operand() {
    let mut ui = compile(
        r#"<template><div class="item" :data-tone="tone"/></template>
        <script lang="rust">#[derive(Default)] struct State { tone: String }</script>
        <style>
        .item[data-tone="warm"] { color: red }
        .item[data-tone="cool"]:hover { color: blue }
        .item[data-tone="cool"]:active { color: green }
        .item[data-tone="quiet"]:focus { color: gray }
        </style>"#,
        Path::new("."),
    )
    .unwrap();
    lower_bindings(&mut ui, |_, _| None).unwrap();
    let condition = ui
        .root
        .descendants()
        .iter()
        .flat_map(|node| &node.attributes)
        .find(|a| a.value.contains("@[data-tone="))
        .unwrap()
        .value
        .clone();
    for value in ["warm", "cool", "quiet"] {
        assert_eq!(
            condition.matches(&format!("@[data-tone={value}]")).count(),
            1,
            "{condition}"
        );
    }
}

#[test]
fn named_custom_listeners_keep_their_dom_type_and_modifiers() {
    let parse = |ty: &str| {
        let mut component = compile(
            &format!(
                r#"<template><div @notice.capture.once="take"/></template>
<script lang="rust">
#[derive(Default)] struct State {{}}
impl State {{ fn take(&mut self, e: {ty}) {{}} }}
</script>"#
            ),
            Path::new("."),
        )?;
        lower_bindings(&mut component, |_, _| None)?;
        Ok::<_, Error>(component)
    };
    {
        let ty = "Event";
        let component = parse(ty).unwrap();
        let attr = &component.root.attributes[0];
        assert_eq!(attr.role, Role::NativeListener);
        assert_eq!(attr.name, "$custom:notice.capture.once");
    }
    for ty in ["MouseEvent", "UnknownEvent"] {
        assert!(parse(ty).is_err(), "{ty}");
    }
}

#[test]
fn custom_dom_listener_does_not_capture_component_notifications() {
    let component = compile(
        r#"<template><Child @notice="take"/></template>
<script lang="rust">
use crate::views::Child;
type State = ();
fn take(state: &mut State, payload: String) {}
</script>"#,
        Path::new("."),
    )
    .unwrap();
    assert!(component.root.imported);
    let listener = &component.root.attributes[0];
    assert_eq!(listener.name, "notice");
    assert_eq!(listener.role, Role::Event);
}
