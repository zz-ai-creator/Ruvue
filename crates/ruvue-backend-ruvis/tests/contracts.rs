use ruvue_backend_ruvis::{Adapter, Capabilities, Diagnostic, Primitive};
use ruvue_compiler::{Access, Contract, Property, ValueType};
use std::{collections::BTreeMap, fs, path::PathBuf};

fn catalog() -> Capabilities {
    let mut primitives = BTreeMap::new();
    for name in ["Window", "Box", "Label"] {
        let mut contract = Contract {
            slot: name != "Label",
            ..Default::default()
        };
        if name == "Label" {
            contract.properties.insert(
                "text".into(),
                Property {
                    ty: ValueType::String,
                    access: Access::Input,
                    required: true,
                },
            );
            contract
                .events
                .insert("change".into(), vec![ValueType::String]);
        }
        primitives.insert(
            name.into(),
            Primitive {
                contract,
                default_model: None,
                content: None,
            },
        );
    }
    Capabilities {
        version: 1,
        roots: ["Window".into()].into(),
        primitives,
    }
}
struct Project(PathBuf);
impl Project {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "ruvue-ruvis-{}-{name}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(path.join("nested")).unwrap();
        Self(path)
    }
    fn write(&self, file: &str, src: &str) {
        fs::write(self.0.join(file), src).unwrap()
    }
    fn error(&self, src: &str) -> Diagnostic {
        self.write("App.ruvue", src);
        Adapter::new(catalog())
            .unwrap()
            .resolve(&self.0.join("App.ruvue"))
            .err()
            .expect("expected failure")
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}
#[test]
fn version_and_catalog_validation() {
    for version in [0, 2, u32::MAX] {
        let mut c = catalog();
        c.version = version;
        assert!(Adapter::new(c).err().unwrap().contains("version"));
    }
    let mut c = catalog();
    c.primitives.get_mut("Label").unwrap().default_model = Some("text".into());
    assert!(Adapter::new(c).is_err());
    let mut c = catalog();
    c.roots.insert("Missing".into());
    assert!(Adapter::new(c).is_err());
}

#[test]
fn resolves_diamond_and_mixed_extensions() {
    let p = Project::new("graph");
    p.write(
        "App.ruvue",
        r#"<script setup>
import Left from './nested/Left.vue'
import Right from "./Right.ruvue"
</script><template><Window><Left/><Right/></Window></template>"#,
    );
    p.write("nested/Left.vue","<script setup>import  Shared  from  '../Shared.ruvue';</script><template><Shared label='left'/></template>");
    p.write("Right.ruvue","<script setup>import Other from './Shared.ruvue'</script><template><Other label='right'/></template>");
    p.write("Shared.ruvue","<script setup>defineProps({label:String})</script><template><Label :text='label'/></template>");
    let graph = Adapter::new(catalog())
        .unwrap()
        .resolve(&p.0.join("App.ruvue"))
        .unwrap();
    assert_eq!(graph.modules.len(), 4);
    let imports = &graph.modules[&graph.entry].imports;
    assert_eq!(
        graph.modules[&imports["Left"]].imports["Shared"],
        graph.modules[&imports["Right"]].imports["Other"]
    );
}

#[test]
fn errors_belong_to_the_declaring_file() {
    let p = Project::new("source");
    let app = "<script setup>import Child from './nested/Child.vue'</script><template><Window><Child/></Window></template>";
    for (child, why, token) in [
        (
            "<template>\n<Box><Unknown/></Box></template>",
            "Unavailable",
            "<Unknown",
        ),
        (
            "<template>\n<Box><Label text='文' unknown='true'/></Box></template>",
            "Unknown property",
            "unknown=",
        ),
        (
            "<script setup>\nimport X from './X.slint'</script><template><Box/></template>",
            "Unsupported import",
            "import X",
        ),
        (
            "<script setup>\nimport X from '../App.ruvue'</script><template><Box/></template>",
            "cycle",
            "import X",
        ),
        (
            "<script setup>\nimport X from './missing.vue'</script><template><Box/></template>",
            "Cannot resolve",
            "import X",
        ),
        (
            "<script setup>\nimport {X} from './foo.vue'</script><template><Box/></template>",
            "default component",
            "import {X}",
        ),
    ] {
        p.write("nested/Child.vue", child);
        let d = p.error(app);
        assert!(d.message.contains(why), "{d}");
        assert!(d.file.ends_with("nested/Child.vue"));
        assert_eq!(d.byte, child.find(token).unwrap());
        assert_eq!(d.line, 2);
        assert_eq!(
            d.column,
            child[..d.byte].rsplit('\n').next().unwrap().chars().count() + 1
        );
    }
}
#[test]
fn checks_model_access_event_types_and_required_inputs() {
    let p = Project::new("links");
    p.write("Row.vue","<script setup>defineProps({label:String})\nconst enabled=model(false)\nconst saved=event<string>()</script><template><Box><Label :text='label' @change='saved'/><slot/></Box></template>");
    let src = r#"<script setup>
import Row from './Row.vue'
const flag=ref(true)
function save(s:string){}
</script><template><Window><Row label="hello" v-model:enabled="flag" @saved="save"><Box/></Row></Window></template>"#;
    p.write("App.ruvue", src);
    Adapter::new(catalog())
        .unwrap()
        .resolve(&p.0.join("App.ruvue"))
        .unwrap();
    for (from, to, why) in [
        ("label=\"hello\"", "", "Missing property"),
        ("ref(true)", "input(false)", "Read-only"),
        ("ref(true)", "ref(1)", "Type mismatch"),
        ("s:string", "s:int", "argument type"),
        ("@saved", "@other", "Undeclared"),
        ("enabled=", "label=", "binding"),
        (
            "import Row",
            "import Row from './Row.vue'; import Row",
            "Duplicate",
        ),
    ] {
        let d = p.error(&src.replace(from, to));
        assert!(d.message.contains(why), "{d}");
    }
}
#[cfg(feature = "json")]
#[test]
fn check_command_reports_version_and_counter() {
    use std::process::Command;
    let exe = env!("CARGO_BIN_EXE_ruvue-ruvis-check");
    let output = Command::new(exe)
        .args([
            "tests/fixtures/capabilities.json",
            "../../examples/counter/Counter.ruvue",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let data: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(data["graph"]["modules"].as_object().unwrap().len(), 1);
    let p = Project::new("version");
    p.write("other.json", r#"{"version":99,"future":true}"#);
    let output = Command::new(exe)
        .arg(p.0.join("other.json"))
        .arg("missing.ruvue")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("version 99"));
}

#[test]
fn rejects_unresolved_types_inside_contracts() {
    let mut caps = catalog();
    caps.primitives
        .get_mut("Label")
        .unwrap()
        .contract
        .events
        .insert(
            "change".into(),
            vec![ValueType::List(Box::new(ValueType::Inferred))],
        );
    assert!(Adapter::new(caps).err().unwrap().contains("Label.change"));
}

#[test]
fn static_tree_is_deterministic_and_interns_resources() {
    let project = Project::new("static");
    project.write("App.ruvue",r#"<template><Window title="Hello"><VerticalLayout padding="8px"><Text>Hello</Text><Text>你好 "Rust"</Text></VerticalLayout><Text text="Hello"/></Window></template>"#);
    let path = project.0.join("App.ruvue");
    let ui = ruvue_backend_ruvis::compile_static(&path).unwrap();
    assert_eq!(ui.resources(), &["Hello", "你好 \"Rust\""]);
    assert_eq!(
        ui.nodes().iter().map(|n| n.parent).collect::<Vec<_>>(),
        [None, Some(0), Some(1), Some(1), Some(0)]
    );
    let code = ui.rust();
    assert_eq!(
        code,
        ruvue_backend_ruvis::compile_static(&path).unwrap().rust()
    );
    assert_eq!(code.matches("scene.append(").count(), 4);
    assert!(code.contains(r#"你好 \"Rust\""#));
    assert!(!code.contains("<template>"));
}

#[test]
fn unsupported_static_inputs_fail_before_generation() {
    let project = Project::new("reject");
    for (src, expected) in [
        (r#"<template><Window width="50%"/></template>"#, "pixels"),
        (
            r#"<template><Window width="9000px" height="9000px"/></template>"#,
            "surface",
        ),
        (
            r#"<template><Window><Text>{{ value }}</Text></Window></template>"#,
            "Interpolation",
        ),
        (
            r#"<template><Window><Text/></Window></template>"#,
            "Missing property",
        ),
        (
            r#"<script setup>const n = ref(0)</script><template><Window/></template>"#,
            "script-free",
        ),
        (
            r#"<template><Window class="test"/></template><style scoped>.test { bogus: 20px; }</style>"#,
            "CSS",
        ),
    ] {
        project.write("App.ruvue", src);
        let e = ruvue_backend_ruvis::compile_static(&project.0.join("App.ruvue")).unwrap_err();
        assert!(e.message.contains(expected), "{e}");
    }
}

#[test]
fn css_grid_keeps_css_line_numbers_and_resolves_scoped_styles() {
    let project = Project::new("layout");
    let src = r#"<template><Window class="theme"><div class="b a"><Text>Title</Text></div></Window></template>
<style scoped>
.theme { --ink: #abc; color: var(--ink); }
.a { grid-column: 2 / span 3; width: 20%; margin: 4px 8px; }
.b { width: 60%; margin-left: 12px; }
</style>"#;
    let ir = ruvue_compiler::compile(src, &project.0).unwrap();
    let decl = &ir.styles[1].values[0];
    assert_eq!(decl.name, "grid-column");
    assert_eq!(
        decl.value,
        ruvue_compiler::Measure::GridPlacement { start: 2, span: 3 }
    );
    project.write("App.ruvue", src);
    let code = ruvue_backend_ruvis::compile_static(&project.0.join("App.ruvue"))
        .unwrap()
        .rust();
    for fragment in [
        "line(2)",
        "span(3)",
        "size.width = percent(0.6)",
        "margin.left = length(12.0)",
        "Ink::Rgb(11189196)",
    ] {
        assert!(code.contains(fragment), "{code}");
    }
}
#[test]
fn style_diagnostics_are_local_and_fail_closed() {
    let project = Project::new("css-errors");
    for decl in [
        "width: -1px",
        "color: var(--missing)",
        "--a: var(--a); background: var(--a)",
        "opacity: 0.5",
        "display: unsupported",
        "font-size: NaNpx",
    ] {
        let src = format!(
            "<template><Window><div class=\"x\"/></Window></template>\n<style scoped>\n.x {{ {decl}; }}\n</style>"
        );
        project.write("App.ruvue", &src);
        let error = ruvue_backend_ruvis::compile_static(&project.0.join("App.ruvue")).unwrap_err();
        assert_eq!(error.line, 3, "{error}");
    }
}

#[test]
fn host_styles_validate_inactive_variants_and_bindings() {
    use ruvue_backend_ruvis::compile_with_switches;
    let project = Project::new("switches");
    let path = project.0.join("App.ruvue");
    let src = r#"<template><Window><div ref="dark" :class="{ enabled: dark }"/></Window></template>
<style scoped>.enabled { background: var(--missing); }</style>"#;
    project.write("App.ruvue", src);
    assert_eq!(compile_with_switches(&path, &["dark"]).unwrap_err().line, 2);
    project.write("App.ruvue", &src.replace("var(--missing)", "#123"));
    assert!(compile_with_switches(&path, &[]).is_err());
    assert!(compile_with_switches(&path, &["dark", "dark"]).is_err());
    assert!(compile_with_switches(&path, &["dark", "extra"]).is_err());
    let code = compile_with_switches(&path, &["dark"]).unwrap().rust();
    assert!(code.contains("Change::Visual(nodes[1]"));
    assert!(!code.contains("Change::Layout(nodes["));
}

#[test]
fn live_bindings_report_invalid_lifetimes() {
    let project = Project::new("live");
    let path = project.0.join("App.ruvue");
    for (body, expected) in [
        (
            r#"<Text v-for="p in people">{{ p.name }}</Text>"#,
            "requires :key",
        ),
        (
            r#"<Text v-for="p in people" :key="p.id">{{ q.name }}</Text>"#,
            "Invalid host binding",
        ),
        (
            r#"<Text v-if="!visible">Test</Text>"#,
            "Invalid host binding",
        ),
        (r#"<div ref="dark" @click="go"/>"#, "switch cannot"),
    ] {
        project.write(
            "App.ruvue",
            &format!("<template><Window>\n{body}\n</Window></template>"),
        );
        let error = ruvue_backend_ruvis::compile_live(&path, &[]).unwrap_err();
        assert!(error.message.contains(expected), "{error}");
        assert_eq!(error.line, 2);
    }
}

#[test]
fn layout_emits_live_component_links() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/Layout.ruvue");
    let src = ruvue_backend_ruvis::compile_live(&path, &["dark", "compact"]).unwrap();
    for fragment in [
        "Some(\"people\")",
        "Some(\".name\")",
        "Some(\"details\")",
        "Some(\"remove\")",
        "Some(\"summary\")",
    ] {
        assert!(src.contains(fragment), "{fragment}");
    }
}

#[test]
fn native_contracts_fail_at_the_element() {
    let project = Project::new("native");
    let path = project.0.join("App.ruvue");
    for (tag, msg) in [
        (
            r#"<LineEdit v-model="active" accessible-label="Name"/>"#,
            "writable string",
        ),
        (r#"<LineEdit v-model="name"/>"#, "accessible-label"),
        (
            r#"<Timer :running="active" interval="0ms" @triggered="tick"/>"#,
            "positive interval",
        ),
        (r#"<div @click="missing.show()"/>"#, "Unknown popup"),
        (
            r#"<PopupWindow ref="panel" height="90px"/>"#,
            "width and height",
        ),
    ] {
        project.write("App.ruvue",&format!("<script setup>\nconst active = ref(false)\nconst name = ref('')\nfunction tick() {{}}\n</script>\n<template><Window>\n{tag}\n</Window></template>"));
        let error = ruvue_backend_ruvis::compile_live(&path, &[]).unwrap_err();
        assert!(error.message.contains(msg), "{error}");
        assert_eq!(error.line, 7);
    }
}

#[test]
fn style_profile_expands_shorthands_and_validates_states() {
    let project = Project::new("style-profile");
    let path = project.0.join("App.ruvue");
    let view = |css: &str| {
        format!(
            r#"<template><Window><div class="x"><Text>Sample</Text></div></Window></template>
<style scoped>
.x {{ {css} }}
</style>"#
        )
    };
    project.write("App.ruvue",&view("margin: -1px 4%; inset: -5px 2px; left: 7px; gap: 4px 8px; flex: 2 1 20%; justify-items: center; justify-self: end; border: 1px solid #abcdef80; overflow: hidden; font-family: sans-serif; text-align: right; white-space: normal; background: var(--missing, #abc)"));
    let code = ruvue_backend_ruvis::compile_program(&path).unwrap().rust;
    for value in [
        "inset.left = length(7.0)",
        "inset.top = length(-5.0)",
        "gap.height = length(4.0)",
        "gap.width = length(8.0)",
        "flex_grow = 2.0",
        "AlignSelf::END",
        "ui::Ink::Rgba(2882400128)",
        "ui::TextAlign::Right",
        "Ink::Rgb(11189196)",
    ] {
        assert!(code.contains(value), "{value}");
    }
    for decl in [
        "padding: -2px",
        "inset: 1em",
        "grid-template-columns: repeat(257, 1fr)",
        "grid-template-columns: repeat(0, 1fr)",
        "box-shadow: 0 0 -1px #000",
        "border: 1px dashed #fff",
        "line-height: 0",
        "color-scheme: sepia",
        "flex: 1 -2 auto",
        "--a: var(--b); --b: var(--a); color: var(--a, #fff)",
    ] {
        project.write("App.ruvue", &view(decl));
        let err = ruvue_backend_ruvis::compile_program(&path)
            .err()
            .expect(decl);
        assert_eq!(err.line, 3, "{decl}");
    }
    project.write(
        "App.ruvue",
        &view("background: #fff").replace("</style>", ".x:hover { color: broken; }</style>"),
    );
    assert!(ruvue_backend_ruvis::compile_program(&path).is_err());
}

#[test]
fn inline_style_requires_known_scalar_slots() {
    let project = Project::new("style-bindings");
    let path = project.0.join("App.ruvue");
    for expr in [
        "width: missing",
        "width: enabled",
        "color: size",
        "width: size, width: size",
        "width: size + 1",
    ] {
        project.write(
            "App.ruvue",
            &format!(
                r#"<script setup>
const enabled = ref(true)
const size = ref(20)
</script>
<template><Window><div :style="{{ {expr} }}"/></Window></template>"#
            ),
        );
        assert!(
            ruvue_backend_ruvis::compile_program(&path).is_err(),
            "{expr}"
        );
    }
}
