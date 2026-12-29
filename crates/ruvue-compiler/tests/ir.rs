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
fn script_prop_descriptors_validate_scalar_defaults() {
    let parse = |field: &str| {
        compile(
            &format!(
                r#"<template><div/></template>
<script setup lang="js">const props=defineProps({{field:{{{field}}}}})</script>"#
            ),
            Path::new("."),
        )
    };
    let ir = parse("type: Boolean, default: undefined").unwrap();
    assert!(!ir.interface.properties["field"].required);
    assert_eq!(ir.setup.defaults["field"], "undefined");
    assert!(
        parse("type: String, required: true")
            .unwrap()
            .interface
            .properties["field"]
            .required
    );
    for bad in [
        "type: Boolean, default: 1",
        "type: String, default: undefined",
        "type: Number, default: '2'",
        "type: Boolean, required: 'true'",
        "type: Number, validator: check",
        "default: 1",
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn portable_component() {
    let src = r#"<script setup>
defineProps({ label: String })
const active=defineModel<boolean>('active')
const emit=defineEmits<{ done: [string, int] }>()
function toggle(){ active.value=!active.value }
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
fn native_surface_watch_reports_host_requirement_after_validating_setup() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/bitmap");
    let resolver = Resolver::standalone(&dir);
    let parse = |source: &str| {
        let src = format!(
            r#"<script setup lang="ts">
import {{ make, preview }} from "./frames.rs"
const feed = make()
const picture = preview(feed)
let variable = picture
const visible = ref(true)
</script>
<template><window><surface v-bind:source="{source}"/></window></template>"#
        );
        let component = compile_with_resolver(&src, &dir, &resolver).unwrap();
        (component, src.find("v-bind:source").unwrap())
    };
    for source in ["picture", "visible ? picture : null"] {
        let (mut component, offset) = parse(source);
        let mut watch = component.clone();
        let error = rust::adapt_watch_root(&mut watch, &dir, &resolver).unwrap_err();
        assert_eq!(error.offset, offset);
        assert!(error.message.contains("compiled host"), "{error:?}");
        rust::adapt_parent(&mut component, &dir, &resolver).unwrap();
        lower_bindings(&mut component, |_, _| None).unwrap();
        assert!(component.setup.code.contains("__rvSurfaceId("));
    }
    for source in [
        "preview(feed)",
        "variable",
        "visible",
        "picture ? picture : null",
    ] {
        let (mut component, offset) = parse(source);
        let mut watch = component.clone();
        let error = rust::adapt_watch_root(&mut watch, &dir, &resolver).unwrap_err();
        let normal = lower_bindings(&mut component, |_, _| None).unwrap_err();
        assert_eq!(error.offset, offset);
        assert_eq!(error.message, normal.message, "{source}");
    }
}

#[test]
fn examples_without_backend() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ruvue-backend-ruvis/examples");
    for file in [
        "Hello",
        "Layout",
        "Settings",
        "Styles",
        "Recorder",
        "Components",
        "Instances",
    ] {
        let path = dir.join(format!("{file}.rv"));
        let ui = compile(
            &std::fs::read_to_string(&path).unwrap(),
            path.parent().unwrap(),
        )
        .unwrap();
        assert_eq!(ui.root.tag, "window");
    }
}

#[test]
fn built_in_aliases_do_not_rewrite_component_props_or_case_sensitive_values() {
    let c = compile(
        r#"<template><window>
      <Label className="Keep" readOnly="Original" ariaLabel="Preserve"/>
      <label htmlFor="UserID" className="Contact">Email</label>
      <input TYPE="EMAIL" ID="UserID" data-Status="Ready" ariaLabel="Email" readOnly="READONLY"/>
      <figure><figcaption>Photo</figcaption></figure>
    </window></template>"#,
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
        <script setup lang="ts">const tone = ref("cool")</script>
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
<script setup lang="ts">
function take(e: {ty}) {{ console.log(e.type) }}
</script>"#
            ),
            Path::new("."),
        )?;
        lower_bindings(&mut component, |_, _| None)?;
        Ok::<_, Error>(component)
    };
    for ty in [
        "Event",
        "CustomEvent",
        "CustomEvent<string>",
        "CustomEvent<{id: number}>",
    ] {
        let component = parse(ty).unwrap();
        let attr = &component.root.attributes[0];
        assert_eq!(attr.role, Role::NativeListener);
        assert_eq!(attr.name, "$custom:notice.capture.once");
    }
    for ty in [
        "MouseEvent",
        "CustomEvent<string> | MouseEvent",
        "CustomEvent<number, string>",
    ] {
        assert!(parse(ty).is_err(), "{ty}");
    }
}

#[test]
fn custom_dom_listener_does_not_capture_component_notifications() {
    let mut component = compile(
        r#"<template><Child @notice="take"/></template>
<script setup lang="ts">
import Child from "./Child.rv"
function take(payload: string) { console.log(payload) }
</script>"#,
        Path::new("."),
    )
    .unwrap();
    assert!(component.root.imported);
    lower_bindings(&mut component, |_, _| None).unwrap();
    let listener = &component.root.attributes[0];
    assert_eq!(listener.name, "notice");
    assert_eq!(listener.role, Role::Event);
}
