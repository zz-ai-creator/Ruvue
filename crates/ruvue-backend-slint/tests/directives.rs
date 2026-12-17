use ruvue_backend_slint::{Registry, compile_in, compile_with};
use std::path::Path;
const APP: &str = include_str!("../../../examples/settings/Settings.ruvue");

#[test]
fn settings_directives() {
    let reg = Registry::new().unwrap();
    let dir = Path::new("../../examples/settings");
    let code = compile_in(APP, &reg, dir).unwrap();
    for part in [
        "callback rv-event-changed(string);",
        "root.rv-event-report()",
        "rv-event-changed(rv-arg) =>",
        "if !root.rv-notify : Text",
        "for rv-loop-channel in root.rv-channels : Text",
        "text: rv-loop-channel",
        "font-weight: (root.rv-dirty ? 700 : 400)",
        "width: 155px",
    ] {
        assert!(code.contains(part), "{part}");
    }
    assert_eq!(
        code.matches("color: (root.rv-dirty ? Palette.accent-background : Palette.foreground)")
            .count(),
        2
    );
    for (a, b) in [
        ("@changed", "@unknown"),
        ("name: string", "name: number"),
        ("@changed=\"remember\"", "@changed=\"reset\""),
    ] {
        assert!(compile_in(&APP.replace(a, b), &reg, dir).is_err());
    }
}

#[test]
fn scope_and_models() {
    let reg = Registry::new().unwrap();
    let script = r#"<script setup>
const items = ref(['A, B', 'C'])
const visible = ref(true)
const closed = event()
function close() { items.value = []; closed() }
</script>"#;
    let template = r#"<template><Window><VerticalLayout v-if="visible">
<HorizontalLayout v-for="(item, i) in items"><Text>{{ i }}</Text><LineEdit :text="item"/></HorizontalLayout>
<Button @click="close">Clear</Button></VerticalLayout></Window></template>"#;
    let code = compile_with(&format!("{script}{template}"), &reg).unwrap();
    for part in [
        "rv-loop-item[rv-loop-i]",
        "text: rv-loop-item",
        "root.rv-event-close();",
        "callback rv-event-close();",
        "callback rv-event-closed();",
    ] {
        assert!(code.contains(part));
    }
    for invalid in [
        "<Text v-if='items'/>",
        "<Text v-for='x in visible'/>",
        "<Text v-if='visible' v-for='x in items'/>",
        "<Text v-for='x in items'/><Text>{{ x }}</Text>",
        "<Text v-for='items in items'/>",
        "<Text :style=\"{ color: items ? '#fff' : '#000' }\"/>",
        "<Text :style=\"{ width: visible ? '1px' : '2ms' }\"/>",
        "<Text :class=\"visible ? 'missing' : 'other'\"/>",
    ] {
        let src = format!("{script}<template><Window>{invalid}</Window></template>");
        assert!(compile_with(&src, &reg).is_err(), "{invalid}");
    }
}

#[test]
fn script_payloads_reach_runtime() {
    let reg = Registry::new().unwrap();
    for stmt in ["done()", "done(true)", "done(1)"] {
        let src = format!(
            "<script setup>const done = event<string>()\nfunction save(){{ {stmt} }}</script><template><Window/></template>"
        );
        let g = ruvue_backend_slint::compile_mapped(&src, &reg, Path::new("Event.ruvue")).unwrap();
        let js = g.javascript.unwrap();
        assert!(js.contains("__rv.event("));
        assert!(js.contains(stmt));
    }
}
