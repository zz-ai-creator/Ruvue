use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
// The host tests share a Cargo artifact. Keep the build and its cache
// assertion together so another generated host cannot replace it in between.
static HOST_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn fixture(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ruvue-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    dir
}
fn cli(dir: &Path, args: &[&str], ok: bool) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let r = Command::new(env!("CARGO_BIN_EXE_ruvue"))
        .args(args)
        .arg("--json")
        .current_dir(dir)
        .env("RUVUE_CACHE_DIR", root.join("target/ruvue"))
        .env("RUVUE_OUTPUT_DIR", root.join("target/ruvue/m3-regression"))
        .output()
        .unwrap();
    let data: Value =
        serde_json::from_slice(&r.stdout).unwrap_or_else(|_| panic!("{args:?} {r:?}"));
    assert_eq!(r.status.success(), ok, "{args:?} {data}");
    assert_eq!(data["schemaVersion"], 1);
    assert_eq!(data["ok"], ok);
    data
}
#[test]
fn discovery_and_mixed_imports() {
    let dir = fixture("context");
    cli(&dir, &["new", "app"], true);
    cli(&dir, &["new", "app"], false);
    let app = dir.join("app");
    assert_eq!(
        fs::read(app.join("LICENSE-Ruvue.txt")).unwrap(),
        include_bytes!("../../../LICENSE")
    );
    assert_eq!(
        fs::read(app.join("MIT-legacy-Ruvue.txt")).unwrap(),
        include_bytes!("../../../licenses/MIT-legacy.txt")
    );
    assert!(
        fs::read_to_string(app.join("ATTRIBUTION-Ruvue.txt"))
            .unwrap()
            .contains("#Ruvue")
    );
    assert!(!app.join("LICENSE").exists());
    let info = cli(&app, &["context"], true);
    assert_eq!(info["components"][0]["alias"], "Counter");
    assert_eq!(info["capabilities"]["defaultExtension"], ".ruvue");
    assert_eq!(info["capabilities"]["frozen"], true);
    assert_eq!(info["capabilities"]["staticContract"], "1.0");
    assert!(cli(&app, &["inspect", "Counter"], true)["components"].is_array());
    let button = cli(&app, &["inspect", "Button"], true);
    assert_eq!(button["properties"]["width"]["type"], "length");
    assert_eq!(
        button["events"]["clicked"]["arguments"],
        serde_json::json!([])
    );
    assert!(
        cli(&app, &["themes"], true)["tokens"]
            .as_array()
            .unwrap()
            .contains(&Value::from("--palette-background"))
    );
    let src = fs::read_to_string(app.join("App.ruvue")).unwrap();
    let before = cli(&app, &["emit"], true);
    fs::copy(app.join("Counter.ruvue"), app.join("Counter.vue")).unwrap();
    fs::write(app.join("App.vue"), &src).unwrap();
    fs::write(
        app.join("App.ruvue"),
        src.replace("Counter.ruvue", "Counter.vue"),
    )
    .unwrap();
    for entry in ["App.ruvue", "App.vue"] {
        assert_eq!(before["slint"], cli(&app, &["emit", entry], true)["slint"]);
        cli(&app, &["check", entry], true);
    }
    fs::write(
        app.join("Counter.vue"),
        "<template>\n<UnknownThing/>\n</template>",
    )
    .unwrap();
    let bad = cli(&app, &["check"], false);
    let err = &bad["diagnostics"][0];
    assert_eq!(err["line"], 2);
    assert!(err["file"].as_str().unwrap().ends_with("Counter.vue"));
    assert_eq!(err["code"], "RV1001");
    assert!(err["suggestion"].is_string());
    fs::write(
        app.join("Error.vue"),
        "<template><Window><Rectangle row=\"2\"/></Window></template>",
    )
    .unwrap();
    assert_eq!(
        cli(&app, &["check", "Error.vue"], false)["diagnostics"][0]["code"],
        "RV2000"
    );
    fs::remove_dir_all(dir).unwrap();
}
#[test]
#[ignore = "builds the software preview host"]
fn preview_and_incremental_build() {
    let _guard = HOST_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let dir = fixture("headless");
    cli(&dir, &["new", "example"], true);
    let app = dir.join("example");
    let tree = cli(&app, &["tree"], true);
    assert!(
        tree["elements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["label"] == "Increment")
    );
    assert_eq!(
        cli(&app, &["test", "--scenario", "smoke.json"], true)["cached"],
        true
    );
    fs::write(
        app.join("negative.json"),
        r#"[{"assertVisible":"Missing"}]"#,
    )
    .unwrap();
    let failure = cli(&app, &["test", "--scenario", "negative.json"], false);
    assert!(
        failure["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .contains("Step 1")
    );
    let child = app.join("Counter.ruvue");
    fs::write(
        &child,
        fs::read_to_string(&child)
            .unwrap()
            .replace("Increment", "Add one"),
    )
    .unwrap();
    let changed = cli(&app, &["tree"], true);
    assert_eq!(changed["cached"], false);
    assert!(
        changed["elements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["label"] == "Add one")
    );
    let snap = cli(
        &app,
        &[
            "render", "--width", "460", "--height", "230", "--scale", "2", "--theme", "dark",
        ],
        true,
    );
    assert_eq!(snap["width"], 920);
    assert_eq!(snap["height"], 460);
    assert!(
        fs::read(app.join("preview.png"))
            .unwrap()
            .starts_with(b"\x89PNG\r\n\x1a\n")
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn unified_setup() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let plain = cli(
        &examples,
        &["emit", "hello-world/App.ruvue", "--engine", "v8"],
        true,
    );
    assert_eq!(plain["engine"], "native");
    assert!(plain["javascript"].is_null());
    cli(
        &examples,
        &["emit", "counter/Counter.ruvue", "--engine", "native"],
        false,
    );
    let default = cli(&examples, &["emit", "counter/Counter.ruvue"], true);
    assert_eq!(default["engine"], "quickjs");
    let v8 = cli(
        &examples,
        &["emit", "counter/Counter.ruvue", "--engine", "v8"],
        true,
    );
    assert_eq!(default["javascript"], v8["javascript"]);
    assert_eq!(default["slint"], v8["slint"]);
    let ui = default["slint"].as_str().unwrap();
    let js = default["javascript"].as_str().unwrap();
    for part in ["history.reduce", "count.value * 2", "function increment"] {
        assert!(js.contains(part));
        assert!(!ui.contains(part));
    }
    assert!(ui.contains("root.rv-event-increment()"));
}

#[test]
#[ignore = "builds QuickJS and V8 preview hosts"]
fn worker_scenarios() {
    let _guard = HOST_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    for engine in ["quickjs", "v8"] {
        for path in [
            "counter/Counter",
            "events/Events",
            "people/People",
            "recorder/Recorder",
            "recorder-js/Recorder",
        ] {
            let (dir, name) = path.split_once('/').unwrap();
            cli(
                &examples.join(dir),
                &[
                    "test",
                    &format!("{name}.ruvue"),
                    "--engine",
                    engine,
                    "--scenario",
                    "smoke.json",
                ],
                true,
            );
        }
    }
}

#[test]
fn engine_selection() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/recorder-js");
    let c = cli(&dir, &["context"], true);
    assert_eq!(c["effectiveEngine"], "quickjs");
    assert_eq!(
        cli(&dir, &["context", "--engine", "v8"], true)["effectiveEngine"],
        "v8"
    );
    assert_eq!(
        cli(
            &dir,
            &["emit", "../recorder/Recorder.ruvue", "--engine", "v8"],
            true
        )["engine"],
        "v8"
    );
    assert_eq!(c["script"]["models"]["ticks"], "int");
    assert_eq!(c["script"]["events"]["toggle"], serde_json::json!([]));
    cli(&dir, &["check", "--engine", "native"], false);
    cli(&dir, &["check", "--engine", "unknown"], false);
    assert_eq!(
        cli(&dir, &["emit", "../recorder/Recorder.ruvue"], true)["engine"],
        "quickjs"
    );
    let emit = cli(&dir, &["emit"], true);
    assert!(
        emit["javascript"]
            .as_str()
            .unwrap()
            .contains("history.push")
    );
    assert!(!emit["slint"].as_str().unwrap().contains("history.push"));
}
#[test]
#[ignore = "builds two QuickJS preview hosts"]
fn dynamic_bridge() {
    let _guard = HOST_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let recorder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/recorder-js");
    cli(&recorder, &["test", "--scenario", "smoke.json"], true);
    let d = fixture("bridge");
    fs::write(
        d.join("App.vue"),
        r#"<script setup>
import './logic.js'
const message = model('hello')
const times = model(1)
const send = event<[string, int]>()
function forward() { send(message.value, times.value) }
</script>
<template><Window width="300px" height="200px"><VerticalLayout>
<LineEdit v-model="message"/><Button @click="forward">Send</Button>
<Text>{{ message }}</Text>
</VerticalLayout></Window></template>"#,
    )
    .unwrap();
    fs::write(
        d.join("logic.js"),
        "function send(s,n){Promise.resolve().then(()=>{message.value=s+' '+n;times.value++})}",
    )
    .unwrap();
    fs::write(d.join("steps.json"),r#"[{"click":"Send"},{"assertVisible":"hello 1"},{"click":"Send"},{"assertVisible":"hello 1 2"}]"#).unwrap();
    let args = ["test", "--engine", "quickjs", "--scenario", "steps.json"];
    cli(&d, &args, true);
    fs::write(d.join("logic.js"), "function send(){ times.value=1.5 }").unwrap();
    let bad = cli(&d, &args, false);
    assert!(bad.to_string().contains("int32"), "{bad}");
    fs::write(d.join("logic.js"), "function send(").unwrap();
    cli(&d, &["check", "--engine", "quickjs"], false);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn independent_cli() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ruvue"))
        .args([
            "inspect",
            "Kit.Panel",
            "--lib",
            "Kit=../../examples/registry/vendor/index.slint",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(
        String::from_utf8(out.stdout)
            .unwrap()
            .contains("resized: callback(length)")
    );
}

#[test]
fn cli_emit() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ruvue"))
        .args([
            "emit",
            "../../examples/hello-world/App.ruvue",
            "--target",
            "slint",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(
        String::from_utf8(out.stdout)
            .unwrap()
            .contains("export component App")
    );
}

#[test]
fn runtime_event_policies() {
    let dir = fixture("policies");
    fs::write(
        dir.join("App.ruvue"),
        r#"<script setup>
import './logic.js'
const delta = event<[float, float]>()
const label = event<string>()
</script>
<template><Window/></template>"#,
    )
    .unwrap();
    fs::write(
        dir.join("logic.js"),
        "function delta(x,y){} function label(s){}",
    )
    .unwrap();
    for (key, policy, valid) in [
        ("delta", "accumulate", true),
        ("label", "latest", true),
        ("label", "accumulate", false),
        ("delta", "drop", false),
        ("absent", "latest", false),
    ] {
        fs::write(dir.join("ruvue.json"),serde_json::json!({"entry":"App.ruvue","runtime":{"engine":"quickjs","events":{(key):policy}}}).to_string()).unwrap();
        let doc = cli(&dir, &["context"], valid);
        if valid {
            assert_eq!(doc["script"]["policies"][key], policy);
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn ui_backend_and_ir() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let data = cli(
        &root,
        &[
            "ir",
            "settings/Settings.ruvue",
            "--backend",
            "slint",
            "--engine",
            "v8",
        ],
        true,
    );
    assert_eq!(data["backend"], "slint");
    assert_eq!(data["engine"], "v8");
    assert_eq!(data["irVersion"], 1);
    let entry = &data["components"]["0"];
    assert_eq!(entry["root"]["tag"], "Window");
    assert_eq!(
        entry["interface"]["properties"]["dirty"]["access"],
        "Computed"
    );
    assert!(!entry["links"].as_array().unwrap().is_empty());
    assert!(data["sources"].as_array().unwrap().len() > 1);
    assert!(data.get("slint").is_none() && data.get("javascript").is_none());
    let d = fixture("backend");
    fs::write(
        d.join("ruvue.json"),
        r#"{"entry":"App.ruvue","backend":"rust"}"#,
    )
    .unwrap();
    fs::write(d.join("App.ruvue"), "<template><Window/></template>").unwrap();
    assert!(
        cli(&d, &["ir"], false)
            .to_string()
            .contains("Unavailable UI backend")
    );
    let ui = cli(&d, &["ir", "--backend", "slint"], true);
    assert_eq!(ui["engine"], "native");
    fs::remove_dir_all(d).unwrap();
}
