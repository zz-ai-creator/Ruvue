use ruvue_backend_slint::{Registry, compile_in, compile_static, compile_with};
use std::path::Path;

#[test]
fn default_window_needs_no_extension() {
    let src = include_str!("../../../examples/hello-world/App.ruvue");
    let code = compile_static(src).unwrap();
    assert!(code.starts_with("import { CheckBox, LineEdit, Switch } from \"std-widgets.slint\";"));
    assert_eq!(code.matches("import {").count(), 1);

    assert!(code.contains("font-weight: 700;"));
    assert!(code.contains("spacing: 10px;"));
}

#[test]
fn native_layout_and_names() {
    let reg = Registry::new().unwrap();
    for tag in [
        "Window",
        "Text",
        "Image",
        "GridLayout",
        "FlexboxLayout",
        "Button",
        "LineEdit",
        "CheckBox",
    ] {
        assert!(reg.describe(tag).is_some(), "{tag}");
    }
    assert!(reg.describe("MissingAction").is_none());
    let src = r#"<template><Window width="300px"><Rectangle><Text class="t">OK</Text></Rectangle></Window></template><style scoped>.t {text-align:center;font-weight:600;}</style>"#;
    let code = compile_with(src, &reg).unwrap();
    assert!(!code.contains("import "));
    assert!(code.contains("horizontal-alignment: center;"));
    assert!(compile_with(&src.replace("Window", "UnknownWindow"), &reg).is_err());
    for bad in [
        "<SampleText/>",
        "<MissingAction/>",
        "<Window/>",
        "<Row/>",
        "<Button primary=\"maybe\"/>",
        "<Button clicked=\"go\"/>",
    ] {
        assert!(
            compile_with(
                &format!("<template><Window>{bad}</Window></template>"),
                &reg
            )
            .is_err(),
            "{bad}"
        );
    }
}
#[test]
fn context_and_deduplication() {
    let src = r#"<template><Window><TabWidget><Tab title="Test"><GridLayout>
        <Row><Button>Ok</Button><Button>Cancel</Button></Row>
    </GridLayout></Tab></TabWidget></Window></template>"#;
    let code = compile_static(src).unwrap();
    assert!(code.starts_with("import { Button, TabWidget } from \"std-widgets.slint\";"));
    assert!(code.contains("Row {"));
    assert!(code.contains("Tab {"));
}

#[test]
fn explicit_libraries_and_conflicts() {
    let mut reg = Registry::new().unwrap();
    let dir = Path::new("tests/libs/collision.slint");
    assert!(reg.add("", dir).unwrap_err().message.contains("Duplicate"));
    reg.add("Kit", dir).unwrap();
    let s = compile_with(
        "<template><Window><Button>Std</Button><Kit.Button>My</Kit.Button></Window></template>",
        &reg,
    )
    .unwrap();
    assert!(s.contains("import { Button } from \"std-widgets.slint\";"));
    assert!(s.contains("Button as RuvueLib3XKit-Button"));
    reg.add("Ext", Path::new("tests/ui/base")).unwrap();
    assert!(reg.describe("Ext.SampleText").is_some());
}
#[test]
fn image_source_uses_template_directory() {
    let reg = Registry::new().unwrap();
    let src =
        r#"<template><Window><Image source="mark.svg" image-fit="contain"/></Window></template>"#;
    let s = compile_in(src, &reg, Path::new("tests")).unwrap();
    assert!(s.contains("@image-url(") && s.contains("/tests/mark.svg"));
    assert!(compile_in(src, &reg, Path::new("tests/libs")).is_err());
}
