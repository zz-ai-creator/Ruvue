use ruvue_compiler::compile;
use std::path::Path;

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
