use ruvue_backend_slint::{Registry, compile_mapped, compile_with};
use std::path::Path;
const REC: &str = include_str!("../../../examples/recorder/Recorder.ruvue");
fn check(src: &str, r: &Registry) -> String {
    let g = compile_mapped(src, r, Path::new("Example.ruvue")).unwrap();
    let (failed, log) = g.check();
    assert!(!failed, "{log:?}\n{}", g.slint);
    assert_eq!(
        g.slint.lines().count(),
        serde_json::from_str::<serde_json::Value>(&g.source_map()).unwrap()["lines"]
            .as_array()
            .unwrap()
            .len()
    );
    g.slint
}
#[test]
fn declarations_and_effects() {
    let reg = Registry::new().unwrap();
    let code = check(REC, &reg);
    for item in [
        "Timer {",
        "changed rv-running",
        "animate opacity",
        "@linear-gradient",
        "drop-shadow-blur",
        "transform-origin",
        "rv-child-info.show()",
        "@tr(",
        "MenuItem {",
        "callback rv-event-toggle()",
    ] {
        assert!(code.contains(item), "{item}");
    }
    assert_eq!(code.matches("init =>").count(), 1);
    check(
        &REC.replace("linear-gradient(90deg", "radial-gradient(circle"),
        &reg,
    );
    check(
        include_str!("../../../examples/recorder/Confirm.ruvue"),
        &reg,
    );
    for (a, b) in [
        ("1s\" @triggered", "10px\" @triggered"),
        ("info.show()", "info.start()"),
        ("@changed-running", "@changed-missing"),
        ("0px 3px 6px", "0px 3px -3px"),
        ("90deg", "90px"),
        ("100%);", "105%);"),
        ("180ms", "1px"),
        ("scale(1)", "scale(foo)"),
        ("seconds | ticks", "seconds | running"),
    ] {
        let bad = REC.replace(a, b);
        assert_ne!(REC, bad, "{a}");
        let e = compile_with(&bad, &reg).expect_err(a);
        assert!(e.offset > 0, "{a}: {}", e.message);
    }
}
#[test]
fn native_methods_and_interop() {
    let mut reg = Registry::new().unwrap();
    reg.add("Test", Path::new("tests/libs/events.slint"))
        .unwrap();
    let src = r#"<script setup>
function valid(input: string): boolean { return input !== '' }
</script>
<template><Window>
<Test.EventSource @validate="valid"/>
<Timer ref="clock" interval="100ms" running="false"/>
<Button @click="clock.start()"/>
<Button @click="clock.restart()"/>
<Button @click="clock.stop()"/>
</Window></template>"#;
    assert!(
        compile_with(src, &reg)
            .unwrap_err()
            .message
            .contains("synchronous return")
    );
    let code = check(
        &src.replace("<Test.EventSource @validate=\"valid\"/>", ""),
        &reg,
    );
    assert!(code.contains("rv-child-clock.start()"));
    for (a, b) in [
        ("boolean", "int"),
        ("return input !== ''", ""),
        ("string", "int"),
        ("clock.start()", "useTimer()"),
        ("100ms", "100z"),
    ] {
        assert!(compile_with(&src.replace(a, b), &reg).is_err(), "{a}");
    }
}
#[test]
fn typed_statements_and_math() {
    let reg = Registry::new().unwrap();
    let src = r#"<script setup>
const x = ref(3.5)
const display = computed(() => Math.round(Math.abs(x.value)))
function clamp(n: int): int { return Math.min(100, Math.max(0,n)) }
function update() {
    const n = clamp(display.value)
    if (n > 1) { x.value = 0.5 } else { x.value = 1.5 }
}
</script><template><Window><Button @clicked="update">{{ display }}</Button></Window></template>"#;
    check(src, &reg);
    for (a, b) in [
        ("Math.abs", "alert"),
        ("Math.round", "Math.random"),
        ("clamp(display.value)", "clamp()"),
        ("clamp(display.value)", "clamp(x.value)"),
        ("const n", "const x"),
        ("n > 1", "n"),
        ("return Math.min", "return true; return Math.min"),
    ] {
        let changed = src.replace(a, b);
        if a.starts_with("Math.") {
            assert!(compile_with(&changed, &reg).is_err());
        } else {
            let g = compile_mapped(&changed, &reg, Path::new("Math.ruvue")).unwrap();
            assert!(g.javascript.unwrap().contains(b));
            assert!(!g.slint.contains("clamp("));
        }
    }
}
