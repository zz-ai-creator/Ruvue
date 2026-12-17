use ruvue_backend_slint::{Registry, compile_static, compile_with};

#[test]
fn native_demo() {
    let out = compile_static(include_str!("../../../examples/layouts/LayoutDemo.ruvue")).unwrap();
    for part in [
        "GridLayout {",
        "FlexboxLayout {",
        "colspan: 2;",
        "row: 2;",
        "spacing-horizontal: 18px;",
        "spacing-vertical: 9px;",
        "preferred-width: 600px;",
        "Palette.accent-background",
        "flex-wrap: wrap;",
    ] {
        assert!(out.contains(part), "{part}");
    }
    assert!(!out.contains("init =>"));
    assert_eq!(out.matches("import {").count(), 1);
}

#[test]
fn flex_and_theme() {
    let out=compile_static(r#"<template><Window class="w"><div class="f"><Text class="t">A</Text></div></Window></template>
<style scoped>
.w {color-scheme: dark;}
.f {display:flex;flex-direction:row-reverse;justify-content:space-between;align-items:center;align-content:flex-start;padding:1px 2px 3px 4px;background:var(--palette-background)}
.t {order:2;align-self:flex-end}
</style>"#).unwrap();
    for part in [
        "Palette.color-scheme = ColorScheme.dark",
        "flex-wrap: no-wrap",
        "alignment: space-between",
        "cross-axis-alignment: center",
        "cross-axis-line-alignment: start",
        "layout-order: 2",
        "cross-axis-self-alignment: end",
        "padding-left: 4px",
        "padding-bottom: 3px",
        "flex-direction: row-reverse",
    ] {
        assert!(out.contains(part), "{part}");
    }
    assert!(out.find("Rectangle {").unwrap() < out.find("FlexboxLayout {").unwrap());
}

#[test]
fn explicit_grid_lines_and_cascade() {
    let out=compile_static(r#"<template><Window><GridLayout class="g"><Rectangle class="a"/></GridLayout></Window></template>
<style scoped>.g{gap:1px 2px;gap:4px;row-gap:6px}.a{grid-row:2 / 5;grid-column:3;preferred-height:40px;max-height:80px}</style>"#).unwrap();
    for part in [
        "row: 1;",
        "rowspan: 3;",
        "col: 2;",
        "spacing: 4px;",
        "spacing-vertical: 6px;",
        "preferred-height: 40px;",
    ] {
        assert!(out.contains(part), "{part}");
    }
    assert!(!out.contains("spacing-horizontal"));
}

#[test]
fn unsupported_combinations() {
    let reg = Registry::new().unwrap();
    for css in [
        "display:grid;flex-wrap:wrap",
        "display:flex;grid-row:1",
        "grid-column:0",
        "grid-row:1 / span 0",
        "grid-column:3 / 2",
        "align-self:center",
        "min-width:30px;max-width:20px",
        "height:30px;preferred-height:10px",
        "color-scheme:dark",
        "background:var(--palette-unknown)",
        "display:grid;grid-template-columns:1fr",
        "display:flex;align-items:space-around",
    ] {
        let src = format!(
            r#"<template><Window><div class="x"/></Window></template><style scoped>.x{{{css}}}</style>"#
        );
        assert!(compile_with(&src, &reg).is_err(), "{css}");
    }
}
