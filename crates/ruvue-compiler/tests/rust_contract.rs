use ruvue_compiler::compile;
use std::path::Path;

#[test]
fn numeric_contract_carries_native_widths() {
    let src = r#"<template><div/></template><script lang="rust">
struct Props { gain: f32 }
struct Models { amount: Option<f64> }
enum Emit { Changed(f32,f64,i32) }
</script>"#;
    let abi = compile(src, Path::new("."))
        .unwrap()
        .public_api()
        .rust_abi
        .unwrap();
    use ruvue_view::Type::*;
    assert_eq!(abi.version, 1);
    assert_eq!(abi.inputs["gain"], F32);
    assert_eq!(abi.inputs["amount"], F64);
    assert_eq!(abi.events["update:amount"], [F64]);
    assert_eq!(abi.events["changed"], [F32, F64, Int]);
}

#[test]
fn native_public_api_preserves_names_and_presence() {
    let src = r#"<template><div><slot name="footer"/></div></template>
<script lang="rust">
struct Props { file_name: String, show_url: Option<bool> }
struct Models { model_value: Option<i32> }
enum Emit { FileOpened(String), UpdateModelValue(i32), URLChanged }
</script>"#;
    let api = compile(src, Path::new(".")).unwrap().public_api();
    assert!(api.props["fileName"].required);
    assert!(!api.props["showUrl"].required);
    assert!(!api.models["modelValue"].required);
    assert_eq!(api.emits["fileOpened"].len(), 1);
    assert_eq!(api.emits["update:modelValue"].len(), 1);
    assert!(api.emits.contains_key("urlChanged"));
    assert_eq!(api.emits.len(), 3);
    assert!(api.slots.contains("footer"));
    let names = api.rust_names.unwrap();
    assert_eq!(names.props["fileName"], "file_name");
    assert_eq!(names.models["modelValue"], "model_value");
    assert_eq!(names.emits["urlChanged"], "URLChanged");
}

#[test]
fn ambiguous_public_names_are_rejected() {
    for body in [
        "struct Props { file_name:String, fileName: String }",
        "struct Props { id:i32 } enum Emit { URLChanged, UrlChanged }",
        "struct Models { model_value:i32 } enum Emit { UpdateModelValue(String) }",
    ] {
        let src = format!(r#"<template><div/></template><script lang="rust">{body}</script>"#);
        assert!(compile(&src, Path::new(".")).is_err(), "{body}");
    }
}

#[test]
fn component_reports_the_forwarded_dom_interface() {
    let module = compile(
        r#"<template><div/></template><script lang="rust">
#[derive(Default)] struct State {}
enum Emit { ValueChanged(InputEvent,String) }
</script>"#,
        Path::new("."),
    )
    .unwrap();
    let abi = module.public_api().rust_abi.unwrap();
    assert_eq!(
        abi.event_objects["valueChanged"],
        (0, "InputEvent".to_owned())
    );
}

#[test]
fn raw_identifiers_are_rust_syntax_only() {
    let src = r#"<template><div :class="type"/></template><script lang="rust">
struct Props { r#type: Option<String>, r#match: bool }
struct Models { r#move: Option<bool> }
</script>"#;
    let api = compile(src, Path::new(".")).unwrap().public_api();
    assert!(!api.props["type"].required);
    assert!(api.props["match"].required);
    assert!(!api.models["move"].required);
    assert!(api.emits.contains_key("update:move"));
    let abi = api.rust_abi.unwrap();
    assert_eq!(abi.inputs.len(), 3);
    assert!(abi.inputs.contains_key("type"));
    assert!(abi.inputs.contains_key("match"));
    assert!(abi.events.contains_key("update:move"));
}
