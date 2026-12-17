use ruvue_backend_slint::{Registry, compile_in, compile_with};
use std::path::Path;

fn app(script: &str, body: &str) -> String {
    format!(
        "<script setup lang=\"ts\">\n{script}\n</script><template><Window>{body}</Window></template>"
    )
}

#[test]
fn signatures_and_forwarding() {
    let reg = Registry::new().unwrap();
    let src = include_str!("../../../examples/events/Events.ruvue");
    let dir = Path::new("../../examples/events");
    let code = compile_in(src, &reg, dir).unwrap();
    for expected in [
        "accepted(rv-arg) => { root.rv-event-confirmed(rv-arg);",
        "callback rv-event-submitted(string, int);",
        "root.rv-event-submit();",
        "rv-event-submitted(rv-arg, rv-arg1) => { root.rv-event-save(rv-arg, rv-arg1);",
    ] {
        assert!(code.contains(expected), "{expected}")
    }
    for ty in ["int, quantity: string", "string", "string, quantity: float"] {
        let bad = src.replace("string, quantity: int", ty);
        assert!(compile_in(&bad, &reg, dir).is_err());
    }
}

#[test]
fn native_and_imported_callbacks() {
    let mut reg = Registry::new().unwrap();
    reg.add("Test", Path::new("tests/libs/events.slint"))
        .unwrap();
    let script = r#"const label = ref('')
const total = ref(0)
const slider = ref(0.0)
const state = ref(false)
const selected = event<[string, int, boolean]>()
function hit(){total.value++}
function read(x: float){slider.value = x}
function edit(x: int){total.value = x}
function update(text: string, index: int, flag: boolean){label.value = text; total.value = index; state.value = flag}
function send(){selected('a,b', (total.value + 1) * 3, !state.value)}"#;
    let code = compile_with(
        &app(
            script,
            r#"<TouchArea @clicked="hit" @double_clicked="hit"/>
<Slider @changed="read"/><SpinBox @edited="edit"/>
<Test.EventSource @selection-changed="update"/>
<Test.EventSource @selection_changed="selected"/>
<Button @click="send"/>"#,
        ),
        &reg,
    )
    .unwrap();
    for part in [
        "clicked =>",
        "double-clicked =>",
        "changed(rv-arg) =>",
        "edited(rv-arg) =>",
        "selection-changed(rv-arg, rv-arg1, rv-arg2) =>",
        "root.rv-event-selected(rv-arg, rv-arg1, rv-arg2);",
        "root.rv-event-send();",
    ] {
        assert!(code.contains(part), "{part}")
    }
    for (node, why) in [
        (
            "<TouchArea @click='hit' @clicked='hit'/>",
            "Duplicate event",
        ),
        (
            "<Test.EventSource @selection-changed='update' @selection_changed='update'/>",
            "Duplicate event",
        ),
        ("<Test.EventSource @title='hit'/>", "event"),
        ("<Test.EventSource @validate='hit'/>", "return value"),
        (
            "<Test.EventSource @selection-changed='read'/>",
            "argument type",
        ),
        ("<Slider @changed='edit'/>", "argument type"),
        ("<Slider @released='selected'/>", "argument type"),
        ("<TouchArea @pointer-event='hit'/>", "argument type"),
        ("<Button @click='missing'/>", "Undeclared"),
    ] {
        let src = app(script, node);
        let err = compile_with(&src, &reg).unwrap_err();
        assert!(err.diagnostic(&src).contains(why), "{node} {err:?}");
    }
}

#[test]
fn script_payloads_reach_runtime() {
    let reg = Registry::new().unwrap();
    for call in [
        "send('only')",
        "send(3,'s')",
        "send('x',3.5)",
        "send('x',1,2)",
        "send('x',)",
    ] {
        let script = format!("const send = event<[string, int]>()\nfunction fire(){{ {call} }}");
        let g =
            ruvue_backend_slint::compile_mapped(&app(&script, ""), &reg, Path::new("Event.ruvue"))
                .unwrap();
        let js = g.javascript.unwrap();
        assert!(js.contains("__rv.event("));
        assert!(js.contains(call));
    }
}
