use ruvue_compiler::{Registry, compile_static, compile_with};
#[test]
fn counter() {
    let code=compile_static(r#"<script setup>
const count = ref(0)
const doubled = computed(() => count.value * 2)
function increment() { count.value++ }
</script>
<template><Window><VerticalLayout><Text>{{ doubled }}</Text><Button @click="increment">Increment</Button></VerticalLayout></Window></template>"#).unwrap();
    for part in [
        "private property <int> rv-count: 0",
        "rv-doubled: (root.rv-count * 2)",
        "clicked => { root.rv-count = (root.rv-count + 1);",
    ] {
        assert!(code.contains(part), "{part}");
    }
}
#[test]
fn native_bindings() {
    let code = compile_static(
        r#"<script setup>
const value = model('')
const done = output(false)
const active = ref(false)
function mark(){ done.value = !done.value }
</script>
<template><Window><VerticalLayout>
<LineEdit v-model="value" @accepted="mark"/>
<CheckBox v-model="active" @toggled="mark"/>
<Text>hello @click v-model:ok</Text>
</VerticalLayout></Window></template>"#,
    )
    .unwrap();
    for part in [
        "text <=> root.rv-value",
        "checked <=> root.rv-active",
        "accepted =>",
        "toggled =>",
        "out property <bool>",
        "hello @click v-model:ok",
    ] {
        assert!(code.contains(part), "{part}");
    }
}
#[test]
fn diagnostics() {
    let reg = Registry::new().unwrap();
    for (decl, tag, reason) in [
        ("function f(){ x.value = false }", "", "read-only"),
        ("function f(){ y.value = false }", "", "read-only"),
        ("function f(){ a = false }", "", ".value"),
        ("function f(){ a.value = 1 }", "", "type"),
        ("const fail = computed(() => a)", "", ".value"),
        ("const fail = computed(() => a.value + 1)", "", "type"),
        ("", "<Switch v-model='x'/>", "writable"),
        ("", "<Switch v-model='y'/>", "writable"),
        ("", "<LineEdit v-model='a'/>", "type"),
        ("", "<Button @click='missing'/>", "handler"),
        ("", "<Button @hover='missing'/>", "event"),
        ("", "<Switch checked='true' v-model='a'/>", "Duplicate"),
    ] {
        let src = format!(
            "<script setup>const a = ref(true)\nconst x = input(false)\nconst y = computed(() => !a.value)\n{decl}</script><template><Window>{tag}</Window></template>"
        );
        let err = compile_with(&src, &reg).unwrap_err();
        assert!(err.diagnostic(&src).contains(reason), "{err:?}");
    }
}
