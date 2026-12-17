use ruvue_compiler::{Registry, compile_with};

fn app(script: &str, body: &str) -> String {
    format!(
        "<script setup lang=\"ts\">\n{script}\n</script><template><Window>{body}</Window></template>"
    )
}
#[test]
fn literal_inference_and_native_properties() {
    let reg = Registry::new().unwrap();
    let src = app(
        r#"const a = ref(0)
const b = ref(0.0)
const c = ref(0e0)
const d = model<float>(0)
const max = ref<int>(2147483647)
const min = ref(-2147483648)
const exact = ref(16777217)
const weight = ref(600)
const step = input<int>(1)
const result = output<int>(0)
const changed = event<int>()
function send() { result.value = exact.value + step.value; changed(result.value) }"#,
        r#"<Text :font-weight="weight">{{ exact }}</Text><Slider :value="b"/>"#,
    );
    let out = compile_with(&src, &reg).unwrap();
    for expected in [
        "<int> rv-a: 0;",
        "<float> rv-b: 0;",
        "<float> rv-c: 0;",
        "in-out property <float> rv-d: 0;",
        "<int> rv-max: 2147483647;",
        "<int> rv-min: -2147483648;",
        "<int> rv-exact: 16777217;",
        "font-weight: root.rv-weight;",
        "callback rv-event-changed(int);",
    ] {
        assert!(out.contains(expected), "{expected}")
    }
}
#[test]
fn ordered_and_forward_bindings() {
    let reg = Registry::new().unwrap();
    let src = app(
        r#"function inc(){ x.value++ }
const valid = computed(() => !blocked.value && y.value >= 2 || x.value < 0)
const y = computed(() => (x.value + 1) * 2)
const ratio = computed(() => y.value / 3)
const x = ref(1)
const blocked = ref(false)
const sign = computed(() => x.value <= 0 ? -1 : x.value > 2 ? 2 : 1)
const msg = computed(() => 'missing.value + (1)' + ' ? ')
const z = computed(() => 8 - 3 - 2 * 2)"#,
        "",
    );
    let out = compile_with(&src, &reg).unwrap();
    for expected in [
        "<int> rv-y: ((root.rv-x + 1) * 2)",
        "<float> rv-ratio: (root.rv-y / 3)",
        "<bool> rv-valid: ((!(root.rv-blocked) && (root.rv-y >= 2)) || (root.rv-x < 0))",
        "((8 - 3) - (2 * 2))",
        "((root.rv-x <= 0) ? -1 : ((root.rv-x > 2) ? 2 : 1))",
    ] {
        assert!(out.contains(expected), "{expected}\n{out}")
    }
}
#[test]
fn precise_errors() {
    let reg = Registry::new().unwrap();
    for (decl, reason) in [
        ("computed(() => 2147483647 + 1)", "overflow"),
        ("computed(() => --a.value)", "side effect"),
        ("ref(2147483648)", "overflow"),
        ("ref(-2147483649)", "overflow"),
        ("ref<float>(16777217)", "precision"),
        ("ref(16777217.0)", "precision"),
        ("ref(1.6777217e7)", "precision"),
        ("ref(1e90)", "overflow"),
        ("ref(1e-90)", "underflow"),
        ("ref<int>(1.5)", "type"),
        ("computed(() => missing.value + 1)", "Undeclared"),
        ("computed(() => a.value)", "a -> a"),
        (
            "computed(() => b.value)\nconst b = computed(() => a.value)",
            "a -> b -> a",
        ),
        ("computed(() => (2 + 3) * true)", "type"),
        ("computed(() => (2 + 3) * (1 + 2)", "closing parenthesis"),
        ("computed(() => 1 && true)", "type"),
        ("computed(() => true ? 1 : 'x')", "type"),
        ("computed(() => f())", "side effect"),
        ("ref(0)\nfunction change(){a.value = 0.5}", "type"),
        (
            "ref(0)\nconst b = ref(0.5)\nconst c = computed(() => a.value + b.value)",
            "type",
        ),
    ] {
        let src = app(&format!("const a = {decl}"), "");
        let err = compile_with(&src, &reg).unwrap_err();
        assert!(err.diagnostic(&src).contains(reason), "{decl}: {err:?}");
    }
    let src = app("const a = computed(() => 'café' + missing.value)", "");
    assert_eq!(
        compile_with(&src, &reg).unwrap_err().offset,
        src.find("missing").unwrap()
    );
}
#[test]
fn no_implicit_binding_casts() {
    let reg = Registry::new().unwrap();
    for node in [
        r#"<Text :font-weight="f"/>"#,
        r#"<Slider :value="i"/>"#,
        r#"<Rectangle width="4deg"/>"#,
        r#"<Rectangle width="16777217px"/>"#,
    ] {
        assert!(
            compile_with(&app("const i = ref(1)\nconst f = ref(1.0)", node), &reg).is_err(),
            "{node}"
        )
    }
    let dir = std::env::temp_dir().join(format!("ruvue-number-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Child.ruvue");
    std::fs::write(&path,"<script setup>const value = model<int>(0)</script><template><Text>{{ value }}</Text></template>").unwrap();
    for (initial, ok) in [("0", true), ("0.0", false)] {
        let src = app(
            &format!("import Child from './Child.ruvue'\nconst x = ref({initial})"),
            r#"<Child v-model:value="x"/>"#,
        );
        assert_eq!(ruvue_compiler::compile_in(&src, &reg, &dir).is_ok(), ok);
    }
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
