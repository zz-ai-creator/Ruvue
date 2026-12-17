use ruvue_backend_slint::{Registry, compile_with};
fn compile(src: &str, path: &Path) -> Result<String, ruvue_backend_slint::Error> {
    let mut registry = Registry::new()?;
    registry.add("", &path.join("base"))?;
    compile_with(src, &registry)
}
use std::path::Path;

fn emit(src: &str) -> String {
    compile(src, Path::new("tests/ui")).unwrap()
}
fn reject(src: &str) -> String {
    compile(src, Path::new("tests/ui"))
        .unwrap_err()
        .diagnostic(src)
}

#[test]
fn layout_and_cascade() {
    let s = emit(
        r#"<template><Window><div class="b a"><SampleText>Hello</SampleText></div></Window></template>
<style scoped>/* Spacing */ .a{display:flex;gap:2px} .b {gap:8px; padding:0}</style>"#,
    );
    assert!(s.contains("HorizontalLayout {"));
    assert!(s.contains("spacing: 8px;"));
    assert!(s.contains("padding: 0px;"));
    assert!(!s.contains("Rectangle {"));
}

#[test]
fn decorated_layout_keeps_background_outside() {
    let s = emit(
        r#"<template><Window><div class="p"/></Window></template>
<style scoped>.p{display:flex;flex-direction:column;background:#fff;padding:8px}</style>"#,
    );
    let (outer, inner) = s.split_once("VerticalLayout {").unwrap();
    assert!(outer.contains("Rectangle {"));
    assert!(outer.contains("background: #fff;"));
    assert!(!outer.contains("padding:"));
    assert!(inner.contains("padding: 8px;"));
}

#[test]
fn custom_button_and_escaping() {
    let s = emit(
        r#"<template><Window title="A &amp; B"><SampleAction appearance="primary">"Save" \{x}</SampleAction></Window></template>"#,
    );
    assert!(s.contains("SampleAction {"));
    assert!(s.contains(r#"title: "A & B";"#));
    assert!(s.contains(r#"label: "\"Save\" \\{x}";"#));
}

#[test]
fn rejects_dynamic_content_and_invalid_components() {
    for body in [
        "<SampleText>{{ count }}</SampleText>",
        "<MissingAction/>",
        "<SampleAction @click=\"f\"/>",
        "<SampleText :text=\"name\"/>",
        "<SampleText enabled=\"true\"/>",
        "<Missing/>",
        "<SampleText><SampleText/></SampleText>",
        "<div>Plain text</div>",
        "<Window/>",
        "<div class=\"missing\"/>",
        "<SampleAction appearance=\"unknown\"/>",
    ] {
        let s = format!("<template>\n<Window>{body}</Window></template>");
        assert!(reject(&s).starts_with("2:"), "{body}");
    }
    assert!(reject("<script setup></script><template><Window/></template>").contains("script"));
}

#[test]
fn source_locations_and_css_errors() {
    for decl in [
        "gap: 2",
        "backdrop-filter: blur(2px)",
        "color: var(--missing)",
        "gap: 10px",
        "font-weight: 999",
    ] {
        let s = format!(
            "<template><Window><SampleText class=\"a\">café</SampleText></Window></template>\n<style scoped>\n.a {{\n  {decl};\n}}\n</style>"
        );
        let err = reject(&s);
        assert!(err.starts_with("4:3"), "{err}");
    }
    let s = "<template><Window><SampleText>café</SampleText></Window></template>\n<style scoped>/* ππ */ .a:hover{}</style>";
    assert!(reject(s).starts_with("2:24"), "{}", reject(s));
}
