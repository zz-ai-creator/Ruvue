use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_owned()
}
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "ruvue-view-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn emit(&self, source: &str, success: bool) -> Value {
        fs::write(self.0.join("Counter.rv"), source).unwrap();
        invoke(&self.0, &["emit", "Counter.rv"], success)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn invoke(dir: &Path, args: &[&str], success: bool) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_ruvue"))
        .current_dir(dir)
        .args(args)
        .args(["--engine", "native", "--json"])
        .output()
        .unwrap();
    let value: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(
        output.status.success(),
        success,
        "{:?}",
        value["diagnostics"]
    );
    assert_eq!(value["ok"], success);
    value
}

#[test]
fn native_scalar_properties_reject_invalid_names_targets_and_expressions() {
    let f = Fixture::new();
    for (key, decl) in [
        ("--", "width: 12px"),
        ("--bad name", "width: 12px"),
        ("--x", "color: var(--x)"),
        ("--x", "padding-left: calc(var(--x) * )"),
    ] {
        let source = format!(
            r#"<script lang="rust">
#[derive(Default)]
struct State {{ ratio:i32 }}
</script>
<template><window><div :style="{{ '{key}': ratio }}" class="row">Check</div></window></template>
<style scoped>.row {{ {decl}; }}</style>"#
        );
        let report = f.emit(&source, false);
        assert!(!report["diagnostics"].as_array().unwrap().is_empty());
    }
}

#[test]
fn native_scalar_properties_follow_their_declaring_scope() {
    let f = Fixture::new();
    fs::write(
        f.0.join("Counter.rv"),
        r#"<script lang="rust">
#[derive(Default)]
struct State {
    wide: bool,
    ratio: i32,
    length: String,
}
fn init() -> State { State { wide: false, ratio: 3, length: String::new() } }
fn change(s: &mut State) {
    s.wide = !s.wide;
    s.ratio = if s.wide { 4 } else { 3 };
    s.length = if s.wide { "40px".to_string() } else { String::new() };
}
</script>
<template>
  <window title="Scalar" width="400px" height="360px">
    <div class="parent" :class="{ wide: wide }" :style="{ '--ratio': ratio, '--length': length }">
      <button @click="change()">Change</button>
      <div class="scope">
        <div class="leaf">Leaf</div>
        <div class="branch">Branch</div>
        <div class="shadow">Shadow</div>
        <div class="other">Alias</div>
        <div class="fallback">Fallback</div>
        <div class="missing">Absent</div>
        <div class="limit">Limit</div>
        <div class="sibling" :style="{ '--ratio': ratio }">Priority</div>
        <div class="ordinary" :style="{ width: length }">Ordinary</div>
      </div>
    </div>
    <div class="leaf">Outside</div>
  </window>
</template>
<style scoped>
.parent { --space: 24px; --alias: var(--ratio, 1); }
.wide { --space: 32px; }
.leaf { padding-inline-start: calc(var(--ratio, 1) * var(--space, 13px)); }
.branch { padding-left: calc((var(--ratio, 1) - 1) * var(--space)); }
.shadow { --ratio: 2; padding-left: calc(var(--ratio) * var(--space)); }
.other { --ratio: 7; padding-left: calc(var(--alias, 1) * var(--space)); }
.fallback { padding-left: var(--length, 17px); }
.missing { padding-left: var(--length); }
.limit { padding-left: clamp(20px, calc(var(--ratio) * var(--space)), 85px); }
.sibling { --ratio: 5 !important; padding-left: calc(var(--ratio) * var(--space)); }
.ordinary { width: calc(var(--ratio) * var(--space)); }
</style>"#,
    )
    .unwrap();
    fs::write(
        f.0.join("steps.json"),
        r#"[{"tree":true},{"click":"Change"},{"tree":true},{"click":"Change"},{"tree":true}]"#,
    )
    .unwrap();
    let report = invoke(
        &f.0,
        &["test", "Counter.rv", "--scenario", "steps.json"],
        true,
    );
    assert_eq!(report["requiresVm"], false);
    for (i, expected) in [
        (0_usize, [72, 48, 48, 72, 17, 0, 72, 120, 13]),
        (2, [128, 96, 64, 128, 40, 40, 85, 160, 13]),
        (4, [72, 48, 48, 72, 17, 0, 72, 120, 13]),
    ] {
        let layout = |label: &str| {
            let mut matches = report["steps"][i]["elements"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|v| v["label"] == label);
            let rect = &matches.next().unwrap()["layoutBounds"];
            assert!(matches.next().is_none());
            rect
        };
        for (label, x) in [
            "Leaf", "Branch", "Shadow", "Alias", "Fallback", "Absent", "Limit", "Priority",
            "Outside",
        ]
        .into_iter()
        .zip(expected)
        {
            assert_eq!(
                layout(label)["x"].as_f64(),
                Some(f64::from(x)),
                "{label} in step {i}"
            );
        }
        assert_eq!(
            layout("Ordinary")["width"].as_f64(),
            Some(if i == 2 { 40. } else { 72. })
        );
    }
}

#[test]
fn native_finish_holds_only_the_selected_transform_until_cancel() {
    use serde_json::json;
    let f = Fixture::new();
    fs::write(
        f.0.join("Counter.rv"),
        r#"<template><window width="320px" height="220px">
        <button id="box" style="width:80px;height:40px" :data-state="result">Box</button>
        <button @click="finish()">Finish</button>
        <button @click="restore()">Restore</button>
        </window></template>
<script lang="rust">
#[derive(Default)]
struct State { job: Option<app::WebAnimation>, result: String }
impl State {
    fn finish(&mut self, tasks:&mut Tasks<Self>) {
        use app::{AnimationFrames::RotateDegrees, AnimationFill, AnimationOptions, PlaybackState};
        let el = tasks.host().document().get_element_by_id("box").unwrap();
        let opts = AnimationOptions { duration_ms: 150, fill: AnimationFill::Forwards };
        assert!(el.animate_with_options(RotateDegrees(vec![0.]), opts).is_none());
        assert!(el.animate_with_options(RotateDegrees(vec![0., f32::NAN]), opts).is_none());
        let fade = el.animate([app::OpacityKeyframe{opacity:1.},app::OpacityKeyframe{opacity:0.8}],1000).unwrap();
        assert!(fade.pause());
        let job = el.animate_with_options(RotateDegrees(vec![0.,90.]), opts).unwrap();
        assert!(job.finish());
        assert_eq!(job.play_state(), Some(PlaybackState::Finished));
        assert_eq!(job.current_time(), Some(150.));
        assert_eq!(fade.play_state(), Some(PlaybackState::Paused));
        assert!(fade.cancel());
        self.job = Some(job);
        self.result = "held".into();
    }
    fn restore(&mut self) {
        let job = self.job.take().unwrap();
        assert_eq!(job.current_time(), Some(150.));
        assert!(job.play());
        assert_eq!(job.play_state(), Some(app::PlaybackState::Running));
        assert!(job.finish() && job.cancel());
        assert!(!job.finish());
        self.result = "restored".into();
    }
}
</script>"#,
    )
    .unwrap();
    let steps = json!([
        {"assertBounds":{"label":"Box","width":80,"height":40}},
        {"click":"Finish"},
        {"assertDataAttribute":{"id":"box","name":"data-state","value":"held"}},
        {"advanceMs":500},
        {"assertBounds":{"label":"Box","width":40,"height":80}},
        {"click":"Restore"},
        {"assertDataAttribute":{"id":"box","name":"data-state","value":"restored"}},
        {"assertBounds":{"label":"Box","width":80,"height":40}}
    ]);
    fs::write(f.0.join("steps.json"), steps.to_string()).unwrap();
    invoke(
        &f.0,
        &["test", "Counter.rv", "--scenario", "steps.json"],
        true,
    );
}

#[test]
fn native_data_attribute_observes_callback_state_without_visible_text() {
    let f = Fixture::new();
    fs::write(
        f.0.join("Counter.rv"),
        r#"<template><window><div id="panel" :data-changes="changes">
    <button @click="add()">Add</button><span data-state="ready" id="info">Status</span>
    </div></window></template>
<script lang="rust">
#[derive(Default)]
struct State { changes: String }
impl State { fn add(&mut self) { self.changes.push('A'); } }
</script>"#,
    )
    .unwrap();
    let run = |steps: Value, ok| {
        fs::write(f.0.join("steps.json"), steps.to_string()).unwrap();
        invoke(
            &f.0,
            &["test", "Counter.rv", "--scenario", "steps.json"],
            ok,
        )
    };
    use serde_json::json;
    run(
        json!([
            {"assertDataAttribute":{"id":"panel","name":"data-changes","value":""}},
            {"assertDataAttribute":{"id":"panel","name":"data-state","value":null}},
            {"assertDataAttribute":{"id":"info","name":"DATA-STATE","value":"ready"}},
            {"click":"Add"},
            {"assertDataAttribute":{"id":"panel","name":"data-changes","value":"A"}}
        ]),
        true,
    );
    for spec in [
        json!({"id":"panel","name":"data-changes","value":null}),
        json!({"id":"panel","name":"data-state","value":""}),
        json!({"id":"other","name":"data-state","value":null}),
        json!({"id":"info","name":"data-state","value":"READY"}),
        json!({"id":"panel","name":"aria-label","value":null}),
        json!({"id":"panel","name":"data-bad name","value":null}),
        json!({"id":"panel","name":"data-state","value":null,"extra":true}),
        json!({"id":"panel","name":"data-state"}),
        json!({"id":"panel","name":"data-state","value":1}),
    ] {
        let failed = run(json!([{"assertDataAttribute":spec}]), false);
        assert_eq!(failed["diagnostics"][0]["action"], "assertDataAttribute");
    }
}

#[test]
fn editor_maps_incomplete_rust_and_rejects_script_language_mismatch() {
    let f = Fixture::new();
    let prefix = "<template><window>🖌</window></template><script lang=\"rust\">";
    let body = "impl State {\r\n  // </script>\r\n  self.";
    let text = format!("{prefix}{body}</script>");
    fs::write(f.0.join("App.rv"), &text).unwrap();
    let projection = invoke(&f.0, &["editor", "App.rv"], true);
    assert_eq!(projection["byte"], prefix.len());
    assert_eq!(projection["endByte"], prefix.len() + body.len());
    assert_eq!(
        projection["range"]["start"]["character"],
        prefix.encode_utf16().count()
    );
    assert_eq!(projection["range"]["end"]["line"], 2);
    assert_eq!(projection["text"], body);
    assert!(projection.get("edit").is_none());
    fs::write(f.0.join("App.rv"), text.replace("rust", "js")).unwrap();
    invoke(&f.0, &["editor", "App.rv"], false);
}

const TYPE_ERROR: &str = r#"#[derive(Default)] struct State { n: i32 }
impl State {
    fn go(&mut self) { /* 文案🖌 */ self.n = "错误"; }
    fn other(&mut self) { self.n = missing_value; }
}"#;
const UI: &str =
    r#"<template><window><button @click="go()">你好 {{ n }}</button></window></template>"#;

#[test]
fn fast_check_reports_scope_and_rejects_unknown_bindings() {
    let f = Fixture::new();
    let app = format!("{UI}<script lang=\"rust\">{TYPE_ERROR}</script>");
    fs::write(f.0.join("App.rv"), &app).unwrap();
    let data = invoke(&f.0, &["check", "--fast", "App.rv"], true);
    assert_eq!(data["nativeChecked"], false);
    assert_eq!(data["checkMode"], "contracts");
    fs::write(f.0.join("App.rv"), app.replace("{{ n }}", "{{ unknown }}")).unwrap();
    let err = invoke(&f.0, &["check", "--fast", "App.rv"], false);
    assert_eq!(err["diagnostics"][0]["code"], "RV9001");
}

#[test]
#[ignore = "Requires Ruvis and Cargo type checking"]
fn full_check_maps_rustc_ranges_and_related_spans() {
    let f = Fixture::new();
    for external in [false, true] {
        let script = TYPE_ERROR.replace('\n', "\r\n");
        let (path, src) = if external {
            fs::write(
                f.0.join("App.rv"),
                format!("{UI}\r\n<script lang=\"rust\" src=\"./logic.rs\"></script>"),
            )
            .unwrap();
            ("logic.rs", script)
        } else {
            (
                "App.rv",
                format!("{UI}\r\n<script lang=\"rust\">\r\n{script}\r\n</script>"),
            )
        };
        fs::write(f.0.join(path), &src).unwrap();
        for command in ["check", "tree"] {
            let data = invoke(&f.0, &[command, "App.rv"], false);
            let ds = data["diagnostics"].as_array().unwrap();
            for (code, needle) in [("E0308", "\"错误\""), ("E0425", "missing_value")] {
                let d = ds.iter().find(|d| d["rustcCode"] == code).unwrap();
                assert_eq!(d["code"], "RV9002");
                assert!(d["file"].as_str().unwrap().ends_with(path));
                let start = src.find(needle).unwrap();
                assert_eq!(d["byte"], start);
                assert_eq!(d["endByte"], start + needle.len());
                let before = &src[..start];
                let col = before.rsplit('\n').next().unwrap().encode_utf16().count();
                assert_eq!(d["range"]["start"]["character"], col);
                assert_eq!(
                    d["range"]["end"]["character"],
                    col + needle.encode_utf16().count()
                );
                assert_eq!(d["range"]["start"]["line"], before.lines().count() - 1);
                assert!(d["rustc"]["rendered"].as_str().unwrap().contains(code));
                if code == "E0308" {
                    assert_eq!(d["related"][0]["byte"], src.find("self.n").unwrap());
                }
            }
        }
        fs::write(
            f.0.join(path),
            src.replace("\"错误\"", "4").replace("missing_value", "2"),
        )
        .unwrap();
        let valid = invoke(&f.0, &["check", "App.rv"], true);
        assert_eq!(valid["nativeChecked"], true);
        assert_eq!(valid["checkMode"], "full");
    }
}

fn measure_native(dir: &Path, steps: Value) -> Vec<Value> {
    measure_collection(dir, steps, true)
}

fn measure_collection(dir: &Path, steps: Value, prune: bool) -> Vec<Value> {
    measure_options(dir, steps, prune, false)
}

fn measure_options(dir: &Path, steps: Value, prune: bool, window_probe: bool) -> Vec<Value> {
    measure_config(dir, steps, prune, window_probe, true)
}

fn measure_config(
    dir: &Path,
    steps: Value,
    prune: bool,
    window_probe: bool,
    navigation: bool,
) -> Vec<Value> {
    use std::{io::Write, process::Stdio};
    fs::write(dir.join("initial.json"), r#"[{"advanceMs":1}]"#).unwrap();
    let host = invoke(dir, &["test", "App.rv", "--scenario", "initial.json"], true);
    assert_eq!(host["requiresVm"], false);
    assert_eq!(host["behavior"], "rust");
    let mut view = invoke(dir, &["emit", "App.rv"], true)["view"].take();
    view["mode"] = "inspect".into();
    let command = serde_json::json!({
        "command": "measure", "theme": "light", "scale": 1,
        "verifyFrames": true, "windowProbe": window_probe
    });
    let mut process = Command::new(host["executable"].as_str().unwrap())
        .arg(command.to_string())
        .env("RUVUE_NATIVE_PAINT_ONLY", "1")
        .env(
            "RUVUE_NATIVE_SCROLL_NAVIGATION",
            if navigation { "1" } else { "0" },
        )
        .env("RUVUE_NATIVE_PRUNE", if prune { "1" } else { "0" })
        .env("RUVUE_TRACE", "1")
        .env("RUVUE_VIEW_WATCH", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(process.stdin.take().unwrap(), "{view}\n{steps}").unwrap();
    let result = process.wait_with_output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let lines: Vec<Value> = serde_json::Deserializer::from_slice(&result.stdout)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    assert_eq!(lines[2]["done"], true);
    let rows = lines[1].as_array().unwrap();
    assert_eq!(rows.len(), steps.as_array().unwrap().len());
    rows.clone()
}

#[test]
#[ignore = "Builds a native host and moves the focused editor on a virtual timer"]
fn native_list_reorder_keeps_identity() {
    let dir = Fixture::new();
    let app = fs::read_to_string(root().join("apps/cli/tests/fixtures/rust/row/App.rv"))
        .unwrap()
        .replace("\r\n","\n")
        .replace("fn reverse(s: &mut State) {\n    s.items.reverse()",
            "fn reverse(_s: &mut State, tasks: &mut Tasks<State>) {\n    tasks.after(\"swap\", 100, |s| s.items.reverse()).unwrap();");
    fs::write(dir.0.join("App.rv"), app).unwrap();
    let rows = measure_native(
        &dir.0,
        serde_json::json!([
            {"click":"Reverse"},{"click":"A"},{"type":"abc"},{"key":"Control+a"},
            {"advanceMs":100},{"assertFocused":"A"},{"type":"x"},{"assertVisible":"A x false"},
            {"key":"Control+z"},{"assertVisible":"A abc false"},
            {"key":"Control+y"},{"assertVisible":"A x false"},
            {"key":"Tab"},{"assertFocused":"Check A"},{"key":"Shift+Tab"},{"assertFocused":"A"},
            {"key":"Shift+Tab"},{"assertFocused":"Check B"},{"click":"Check A"},{"assertVisible":"A x true"}
        ]),
    );
    let t = &rows[4]["trace"];
    assert_eq!(t["moved"], 2);
    assert_eq!(t["mounted"], 0);
    assert_eq!(t["disposed"], 0);
    assert_eq!(t["reorderedParents"], 1);
}

#[test]
#[ignore = "Builds a native host with two independently ordered groups"]
fn native_list_mixed_changes_only_replace_entering_and_exiting_rows() {
    let dir = Fixture::new();
    fs::write(
        dir.0.join("App.rv"),
        r#"
<template>
  <window width="420px" height="550px">
    <div class="stack">
      <button @click="mix()">Mix</button>
      <div class="stack">
        <button>First</button>
        <button v-for="name in names" :key="name">{{ name }}</button>
        <button>Last</button>
      </div>
      <div class="stack">
        <button v-for="name in names" :key="name">Other {{ name }}</button>
      </div>
    </div>
  </window>
</template>
<script lang="rust">
struct State { names:Vec<String> }
fn init()->State { State { names:vec!["A".into(),"B".into(),"C".into()] } }
fn mix(s:&mut State) {s.names=vec!["D".into(),"C".into(),"A".into()];}
</script>
<style scoped>.stack{display:flex;flex-direction:column;}button{height:32px;}</style>
"#,
    )
    .unwrap();
    let rows = measure_native(
        &dir.0,
        serde_json::json!([
            {"click":"Mix"},{"key":"Tab"},{"assertFocused":"First"},
            {"key":"Tab"},{"assertFocused":"D"},{"key":"Tab"},{"assertFocused":"C"},
            {"key":"Tab"},{"assertFocused":"A"},{"key":"Tab"},{"assertFocused":"Last"},
            {"key":"Tab"},{"assertFocused":"Other D"},{"key":"Tab"},{"assertFocused":"Other C"},
            {"key":"Tab"},{"assertFocused":"Other A"},{"click":"Mix"}
        ]),
    );
    let t = &rows[0]["trace"];
    assert_eq!(t["reorderedParents"], 2);
    assert_eq!(t["moved"], 4);
    // Each button has exactly one text child.
    assert_eq!(t["mounted"], 4);
    assert_eq!(t["disposed"], 4);
    for k in ["mounted", "disposed", "moved", "reorderedParents"] {
        assert_eq!(rows.last().unwrap()["trace"][k], 0);
    }
}

#[test]
#[ignore = "Builds and measures a native list host"]
fn native_list_trace_partitions_work() {
    let dir = Fixture::new();
    let source = root().join("examples/rust-tasks");
    fs::copy(source.join("Entry.rv"), dir.0.join("Entry.rv")).unwrap();
    let numbered=fs::read_to_string(source.join("App.rv")).unwrap().replace("tasks: vec![]",r#"tasks: (1..=1000).map(|id| Task {id,title:format!("Row{id:04}"),done:false}).collect()"#).replace("serial: 0,","serial: 1000,");
    for (template, first) in [
        (&numbered, "1. Row1000"),
        (&numbered.replace("{{ index + 1 }}. ", ""), "Row1000"),
    ] {
        fs::write(dir.0.join("App.rv"), template).unwrap();
        let steps = serde_json::json!([{"click":"Reverse"},{"assertVisible":first},{"click":"Finish Row1000"},{"assertVisible":"Undo Row1000"}]);
        let control = measure_collection(&dir.0, steps.clone(), false);
        let rows = measure_native(&dir.0, steps);
        for (all, fast) in control.iter().zip(&rows) {
            for field in ["frame", "elements", "events", "pixels"] {
                assert_eq!(all[field], fast[field]);
            }
        }
        let t = &rows[0]["trace"];
        for k in [
            "mounted",
            "disposed",
            "moved",
            "reorderedParents",
            "layoutPasses",
            "collected",
            "culledRoots",
            "metricHits",
            "metricMisses",
            "metricBypasses",
            "metricEvictions",
            "shapeCalls",
            "computeMs",
            "flowMs",
            "scrollMs",
            "collectMs",
            "popupMs",
            "reconcileMs",
        ] {
            assert!(t[k].is_number(), "missing {k}");
        }
        assert!(t["layoutPasses"].as_u64().unwrap() > 0);
        let full = control[0]["trace"]["collected"].as_u64().unwrap();
        assert!(full > 6000);
        assert_eq!(control[0]["trace"]["culledRoots"], 0);
        let skipped = t["culledRoots"].as_u64().unwrap();
        assert!(skipped > 900);
        assert_eq!(t["collected"].as_u64().unwrap() + 5 * skipped, full);
        assert_eq!(t["moved"], 1000);
        assert_eq!(t["mounted"], 0);
        assert_eq!(t["disposed"], 0);
        assert_eq!(t["reorderedParents"], 1);
        assert_eq!(rows[2]["trace"]["reorderedParents"], 0);
        assert_eq!(rows[2]["trace"]["moved"], 0);
    }
}

#[test]
fn same_rust_changes_only_the_view_document() {
    let dir = Fixture::new();
    let sample = include_str!("../../../examples/rust-counter/Counter.rv");
    let first = dir.emit(&sample.replace("{{ doubled }}", "{{ state }}"), true);
    let second = dir.emit(
        &sample
            .replace("Count {{ state }}", "Result {{ state > 0 ? doubled : 0 }}")
            .replace("gap: 8px", "gap: 13px")
            .replace("<text>Double", "<text v-if=\"state > 0\">Double")
            .replace("<button @click", "<button v-on:click"),
        true,
    );
    assert_eq!(first["rust"], second["rust"]);
    assert_eq!(first["catalog"], second["catalog"]);
    assert_ne!(first["view"]["nodes"], second["view"]["nodes"]);
    assert_ne!(first["view"]["styles"], second["view"]["styles"]);
    assert_ne!(
        first["view"]["bridge"]["plan"],
        second["view"]["bridge"]["plan"]
    );
    assert!(first["javascript"].is_null());
    assert_eq!(first["requiresVm"], false);
    let rust = first["rust"].as_str().unwrap();
    for name in ["ruvue_quickjs", "ruvue_v8", "ScriptEngine", "__rvEvent_"] {
        assert!(!rust.contains(name), "{name}");
    }
    assert!(rust.contains("Worker::mount"));
    assert!(rust.contains("pub struct Counter;"));
}

#[test]
fn release_emits_typed_tables_without_the_document_host() {
    let dir = Fixture::new();
    let entry = dir.0.join("Counter.rv");
    let sample = include_str!("../../../examples/rust-counter/Counter.rv");
    fs::write(&entry, sample).unwrap();
    let result = invoke(&dir.0, &["emit", "Counter.rv", "--release"], true);
    assert_eq!(result["requiresVm"], false);
    assert!(result.get("view").is_none());
    let code = result["rust"].as_str().unwrap();
    assert_eq!(code.matches("fn native_full(").count(), 1);
    for required in [
        "fn binding_plan()",
        "fn templates()",
        "fn style_",
        "Expr::",
        "Worker::mount",
    ] {
        assert!(code.contains(required), "{required}");
    }
    for forbidden in [
        "app.rvui",
        "decode_document",
        "RUVUE_VIEW_STDIN",
        "ViewUpdates",
        "decode_style(",
    ] {
        assert!(!code.contains(forbidden), "{forbidden}");
    }
    // app.document() is a Web API method. Only the free document() accessor
    // belongs to the dynamic host.
    assert!(!code.replace(".document()", "").contains("document()"));
    let dynamic = invoke(
        &dir.0,
        &["emit", "Counter.rv", "--release", "--dynamic-view"],
        true,
    );
    assert!(dynamic["view"].is_object());
    assert!(
        dynamic["rust"]
            .as_str()
            .unwrap()
            .contains("decode_document")
    );
}

#[test]
fn invalid_expressions_do_not_fall_back_to_a_vm() {
    let dir = Fixture::new();
    let sample = include_str!("../../../examples/rust-counter/Counter.rv");
    for (from, to) in [
        ("{{ state }}", "{{ absent }}"),
        ("{{ state }}", "{{ state = 4 }}"),
        ("{{ doubled }}", "{{ doubled() }}"),
        ("{{ state }}", "{{ state && true }}"),
        ("{{ state }}", "{{ true ? state : false }}"),
        ("@click=\"increment()\"", "@click=\"unknown()\""),
        ("<text>Count", "<text v-if=\"state\">Count"),
        ("<text>Count", "<text v-else>Count"),
        ("<text>Count", "<text v-if=\"true\" v-else>Count"),
        ("lang=\"rust\"", "setup lang=\"rust\""),
    ] {
        let result = dir.emit(&sample.replace(from, to), false);
        assert_eq!(result["diagnostics"][0]["code"], "RV9001", "{to}");
    }
}

#[test]
fn external_syntax_errors_keep_the_original_path() {
    let dir = Fixture::new();
    fs::write(
        dir.0.join("counter.rs"),
        "type State = i32;\nfn bad(;) {}\n",
    )
    .unwrap();
    let result = dir.emit(
        r#"<template><window/></template><script lang="rust" src="./counter.rs"></script>"#,
        false,
    );
    let error = &result["diagnostics"][0];
    assert!(error["file"].as_str().unwrap().ends_with("counter.rs"));
    assert_eq!(error["line"], 2);
    assert_eq!(error["column"], 8);
}

#[test]
fn mixed_rejection_reports_native_parent_chain_and_script_position() {
    let f = Fixture::new();
    for (name, source) in [
        (
            "App.rv",
            r#"<template><window><Shell/></window></template>
<script lang="rust">
use crate::views::Shell;
type State = i32;
</script>"#,
        ),
        (
            "Shell.rv",
            r#"<template><div><Panel/></div></template>
<script lang="rust">
use crate::views::Panel;
type State = i32;
</script>"#,
        ),
        (
            "Panel.rv",
            r#"<template><text>{{ caption }}</text></template>
<script setup lang="js">
const caption = ref("Hi")
</script>"#,
        ),
    ] {
        fs::write(f.0.join(name), source).unwrap();
    }
    let result = invoke(&f.0, &["context", "App.rv"], false);
    let d = &result["diagnostics"][0];
    let chain = d["message"].as_str().unwrap();
    assert!(chain.contains("Only <script"));
    let app = chain.find("App.rv").unwrap();
    let shell = chain.find("Shell.rv").unwrap();
    let panel = chain.find("Panel.rv").unwrap();
    assert!(app < shell && shell < panel);
    assert_eq!(d["code"], "RV9001");
    assert!(d["file"].as_str().unwrap().ends_with("Panel.rv"));
    assert_eq!(d["line"], 2);
}

#[test]
fn native_rejection_includes_the_import_chain() {
    let f = Fixture::new();
    fs::write(f.0.join("App.rv"),r#"<script lang="rust">use crate::views::Child;type State=i32;</script><template><window><Child/></window></template>"#).unwrap();
    fs::write(
        f.0.join("Child.rv"),
        r#"<script lang="rust">struct State {</script><template><text/></template>"#,
    )
    .unwrap();
    let data = invoke(&f.0, &["check", "App.rv", "--fast"], false);
    let d = &data["diagnostics"][0];
    assert!(d["file"].as_str().unwrap().ends_with("Child.rv"));
    assert!(d["message"].as_str().unwrap().contains("App.rv -> "));
}

fn runtime_project(alias: &str) -> Fixture {
    let f = Fixture::new();
    let path = root().join("crates/ruvue");
    fs::write(
        f.0.join("Cargo.toml"),
        format!(
            r#"[workspace]
[package]
name = "runtime-route"
version = "0.1.0"
edition = "2024"
[package.metadata.ruvue]
entry = "App.rv"
[dependencies]
{alias} = {{ package = "ruvue", path = {path:?}, default-features = false }}
"#
        ),
    )
    .unwrap();
    fs::create_dir(f.0.join("src")).unwrap();
    fs::write(f.0.join("src/main.rs"), "fn main() {}").unwrap();
    fs::write(
        f.0.join("App.rv"),
        format!(r#"<template><window width="180px" height="80px"><text>{{{{ n }}}}</text></window></template>
<script lang="rust">
struct State {{ n: i32 }}
fn init() -> State {{
    let viewport = ::{alias}::ruvue_runtime::tasks::WebSource::Viewport;
    let _: {alias}::ruvue_runtime::tasks::WebSource = viewport;
    State {{ n: viewport as i32 }}
}}
</script>"#),
    )
    .unwrap();
    f
}

#[test]
fn project_inspection_distinguishes_cargo_and_preview_runtime_names() {
    for alias in ["ruvue", "renamed_ui"] {
        let f = runtime_project(alias);
        let info = invoke(&f.0, &["inspect", "project"], true);
        let hosts = &info["rustHosts"];
        assert_eq!(
            hosts["application"]["directCrates"],
            serde_json::json!([alias])
        );
        assert_eq!(hosts["preview"]["facade"], alias);
        assert_eq!(hosts["preview"]["runtime"], "ruvue_runtime");
        assert_eq!(hosts["preview"]["forwardedCrates"], serde_json::json!([]));
        let manifests = hosts["application"]["rendererManifests"]
            .as_array()
            .unwrap();
        assert_eq!(manifests.len(), 1);
        assert!(Path::new(manifests[0].as_str().unwrap()).is_file());
        assert!(hosts["preview"]["rendererError"].is_null());
        assert!(Path::new(hosts["preview"]["rendererManifest"].as_str().unwrap()).is_file());
        let invalid = invoke(
            &f.0,
            &["inspect", "project", "--ruvis-path", "missing"],
            true,
        );
        let invalid = &invalid["rustHosts"];
        assert_eq!(invalid["application"], hosts["application"]);
        assert!(invalid["preview"]["rendererManifest"].is_null());
        assert!(
            invalid["preview"]["rendererError"]
                .as_str()
                .unwrap()
                .contains("missing")
        );
    }
}

#[test]
#[ignore = "Builds a native Rust preview with a local Ruvis checkout"]
fn native_preview_resolves_runtime_reexports_without_a_direct_runtime_dependency() {
    let mut pixels = None;
    for alias in ["ruvue", "renamed_ui"] {
        let f = runtime_project(alias);
        let output = f.0.join("preview.png");
        let result = invoke(
            &f.0,
            &[
                "render",
                "--backend",
                "ruvis",
                "--output",
                output.to_str().unwrap(),
            ],
            true,
        );
        assert_eq!(result["width"], 180);
        let executable = Path::new(result["executable"].as_str().unwrap());
        assert_eq!(
            result["executableDirectory"],
            serde_json::json!(executable.parent())
        );
        #[cfg(windows)]
        {
            let icu = executable.with_file_name("icudtl.dat");
            assert_eq!(
                result["toolchain"]["host"]["icuData"]["bytes"],
                icu.metadata().unwrap().len()
            );
        }
        let image = fs::read(output).unwrap();
        assert!(image.starts_with(b"\x89PNG\r\n\x1a\n"));
        if let Some(first) = pixels.replace(image.clone()) {
            assert_eq!(first, image);
        }
    }
}

#[test]
#[ignore = "Builds real Rust behavior hosts"]
fn rust_counter_real_hosts() {
    for (file, scenario) in [
        ("Counter.rv", "test.json"),
        ("Struct.rv", "test.json"),
        ("Interactive.rv", "interactive.json"),
    ] {
        let value = invoke(
            &root().join("examples/rust-counter"),
            &["test", file, "--scenario", scenario],
            true,
        );
        assert_eq!(value["execution"], "rust-view");
        assert_eq!(value["requiresVm"], false);
    }
    let value = invoke(
        &root(),
        &[
            "test",
            "--manifest-path",
            "examples/rust-app/Cargo.toml",
            "--scenario",
            "examples/rust-counter/test.json",
        ],
        true,
    );
    assert_eq!(value["steps"].as_array().unwrap().len(), 8);
}

#[test]
fn native_components_and_lists_are_checked_before_building() {
    let dir = Fixture::new();
    let app = include_str!("../../../examples/rust-tasks/App.rv");
    let child = include_str!("../../../examples/rust-tasks/Entry.rv");
    fs::write(dir.0.join("Entry.vue"), child).unwrap();
    let base = dir.emit(app, true);
    for (before, after) in [
        (":key=\"task.id\"", ""),
        (":key=\"task.id\"", ":key=\"index\""),
        (":key=\"task.id\"", ":key=\"(index)\""),
        ("toggle(task.id)", "toggle(task.title)"),
        ("remove(task.id)", "remove()"),
        ("v-model=\"draft\"", "v-model=\"form\""),
        (":label=\"form.label\"", ":label=\"tasks.length\""),
        ("@submit=\"add\"", "@submit=\"reverse($event)\""),
        ("{{ tasks[0].title }}", "{{ tasks[0].other }}"),
        ("#heading", "#missing"),
    ] {
        let changed = app.replace(before, after);
        assert_ne!(changed, app);
        let rejected = dir.emit(&changed, false);
        assert_eq!(rejected["diagnostics"][0]["code"], "RV9001", "{after}");
    }
    fs::write(
        dir.0.join("Entry.vue"),
        child
            .replace("gap: 6px", "gap: 12px")
            .replace("Add</button>", "Save</button>")
            .replace("\r\n", "\n")
            .replace('\n', "\r\n"),
    )
    .unwrap();
    let changed = dir.emit(
        &app.replace("@click=\"reverse()\"", "v-on:click=\"reverse()\"")
            .replace("toggle(task.id)", "remove(task.id)"),
        true,
    );
    assert_eq!(base["rust"], changed["rust"]);
    assert_ne!(base["view"], changed["view"]);
}

#[test]
fn nested_templates_validate_lexical_scopes_and_keys() {
    let dir = Fixture::new();
    fs::write(
        dir.0.join("Tally.vue"),
        include_str!("fixtures/rust/nested/Tally.vue"),
    )
    .unwrap();
    let sample = include_str!("fixtures/rust/nested/App.rv");
    let emitted = dir.emit(sample, true);
    for (before, after) in [
        (":key=\"item.id\"", ":key=\"group.id\""),
        (":key=\"item.id\"", ":key=\"i\""),
        ("item.id, g, i", "item.id, g, unknown"),
        ("v-model=\"item.title\"", "v-model=\"group.id\""),
        ("i) in group.items", "i) in group.open"),
        ("i) in group.items", ") in group.items"),
        ("v-model=\"item.title\"", "v-model.trim=\"item.title\""),
        ("#hint", "#hint=\"{ label }\""),
        ("groups[0].items[0].tags[0]", "groups[0].items[0].missing"),
        (
            "{{ group.id }} {{ suffix }}",
            "{{ item.title }} {{ suffix }}",
        ),
        (
            "v-on=\"{click: () => reverse()}\"",
            "v-on=\"{[last]: reverse}\"",
        ),
        (
            "<template v-if=\"group.open\"",
            "<template class=\"stack\" v-if=\"group.open\"",
        ),
    ] {
        let input = sample.replace(before, after);
        assert_ne!(input, sample);
        let result = dir.emit(&input, false);
        assert_eq!(result["diagnostics"][0]["code"], "RV9001", "{before}");
    }
    let changed = dir.emit(
        &sample.replace(
            "{{ group.id }} {{ suffix }}",
            "{{ group.id.length }} {{ suffix }}",
        ),
        true,
    );
    assert_eq!(emitted["rust"], changed["rust"]);
    assert_ne!(emitted["view"], changed["view"]);
}

#[test]
fn component_refs_require_matching_public_snapshots() {
    let dir = Fixture::new();
    fs::write(
        dir.0.join("Counter.rv"),
        include_str!("fixtures/rust/refs/Counter.rv"),
    )
    .unwrap();
    let source = include_str!("fixtures/rust/refs/App.rv");
    for (from, to, expected) in [
        ("total: i32", "private_count: i32", "Exposed fields"),
        ("total: i32", "total: bool", "Exposed fields"),
        (
            "ref=\"counter\"/>",
            "ref=\"counter\"/><Counter ref=\"counter\"/>",
            "Duplicate Rust component ref",
        ),
    ] {
        fs::write(dir.0.join("App.rv"), source.replace(from, to)).unwrap();
        let result = invoke(&dir.0, &["emit", "App.rv"], false);
        assert!(
            result["diagnostics"][0]["message"]
                .as_str()
                .unwrap()
                .contains(expected),
            "{result}"
        );
    }
}

#[test]
fn empty_collections_retain_their_shape_at_component_boundaries() {
    let dir = Fixture::new();
    let root = r#"<template><window><Reader :values="values"/></window></template>
<script lang="rust">use crate::views::Reader; type State=i32;
fn values()->Vec<String>{Vec::new()}
fn provide_items()->Vec<String>{Vec::new()}
</script>"#;
    for (fields, expected) in [
        (
            "struct Props { values:Vec<(String,String)> }",
            "Expected StringPairs",
        ),
        (
            "struct Props { values:Vec<String> } struct Inject { items:Option<Vec<(String,String)>> }",
            "Wrong context type",
        ),
    ] {
        fs::write(
            dir.0.join("Reader.rv"),
            format!(
                r#"<template><text>Items</text></template><script lang="rust">{fields}</script>"#
            ),
        )
        .unwrap();
        let result = dir.emit(root, false);
        assert!(
            result["diagnostics"][0]["message"]
                .as_str()
                .unwrap()
                .contains(expected),
            "{result}"
        );
    }
}

#[test]
fn injected_inputs_are_resolved_against_render_ancestors() {
    let dir = Fixture::new();
    fs::write(dir.0.join("Reader.rv"),r#"<template><text>{{ tone }}</text></template><script lang="rust">struct Inject {tone:i32}</script>"#).unwrap();
    for (provider, message) in [
        ("", "Missing context provider"),
        ("fn provide_tone()->bool{true}", "Wrong context type"),
        ("struct Inject {tone:i32}", "cannot require Inject"),
    ] {
        let doc = format!(
            r#"<template><window><Reader/></window></template><script lang="rust">use crate::views::Reader;type State=i32; {provider}</script>"#
        );
        let result = dir.emit(&doc, false);
        assert!(
            result["diagnostics"][0]["message"]
                .as_str()
                .unwrap()
                .contains(message),
            "{result}"
        );
    }
}

#[test]
fn lifecycle_hooks_are_reserved_and_checked() {
    let dir = Fixture::new();
    for code in [
        "fn mounted(x:i32){}",
        "fn props_changed()->i32{1}",
        "fn unmounted(t:&mut Tasks<State>){}",
        "fn mounted(){} fn mounted(){}",
    ] {
        let doc = format!(
            r#"<template><window><text>Test</text></window></template><script lang="rust">type State=i32; {code}</script>"#
        );
        let rejected = dir.emit(&doc, false);
        assert!(
            rejected["diagnostics"][0]["message"]
                .as_str()
                .unwrap()
                .contains("lifecycle hook")
        );
    }
}

#[test]
fn native_float_bindings_preserve_width_and_require_finite_literals() {
    let dir = Fixture::new();
    let app = include_str!("fixtures/rust/float-ports/App.rv");
    fs::write(
        dir.0.join("Meter.rv"),
        include_str!("fixtures/rust/float-ports/Meter.rv"),
    )
    .unwrap();
    dir.emit(app, true);
    for src in [
        app.replace(":factor=\"scale\"", ":factor=\"price\""),
        app.replace(":factor=\"scale\"", "factor=\"NaN\""),
        app.replace(":factor=\"scale\"", "factor=\"1e99\""),
        app.replace("v: f32", "v: f64"),
    ] {
        let diagnostic = dir.emit(&src, false);
        assert_eq!(diagnostic["diagnostics"][0]["code"], "RV9001");
    }
}

#[test]
fn lazy_text_models_require_writable_text_controls() {
    let dir = Fixture::new();
    let app = include_str!("../../../tools/events/Lazy.rv");
    dir.emit(app, true);
    for invalid in [
        "type=\"checkbox\" v-model.lazy=\"title\"",
        "type=\"password\" v-model.lazy=\"title\"",
        "v-model.lazy=\"missing\"",
    ] {
        dir.emit(&app.replacen("v-model.lazy=\"title\"", invalid, 1), false);
    }
}

#[test]
fn rust_model_observers_require_matching_types() {
    let dir = Fixture::new();
    for name in ["Field", "Line", "Stepper", "Flag"] {
        let file = format!("{name}.rv");
        fs::copy(
            root()
                .join("apps/cli/tests/fixtures/rust/controlled")
                .join(&file),
            dir.0.join(file),
        )
        .unwrap();
    }
    let app = include_str!("fixtures/rust/controlled/App.rv");
    dir.emit(app, true);
    dir.emit(
        &app.replacen(":model-value=\"title\"", "v-model=\"title\"", 1),
        true,
    );
    dir.emit(&app.replacen("@update:modelValue=\"request\"", "", 1), true);
    for (before, after) in [
        (
            "@update:modelValue=\"request\"",
            "@update:other=\"request\"",
        ),
        ("@update:checked=\"deny\"", "@update:checked=\"request\""),
        (
            "@update:modelValue=\"request\"",
            "@update:modelValue=\"request\" @update:model-value=\"request\"",
        ),
    ] {
        let rejected = dir.emit(&app.replacen(before, after, 1), false);
        assert_eq!(rejected["diagnostics"][0]["code"], "RV9001");
    }
    let child = include_str!("fixtures/rust/controlled/Field.rv");
    fs::write(
        dir.0.join("Field.rv"),
        child.replace("UpdateModelValue(String)", "UpdateModelValue(i32)"),
    )
    .unwrap();
    let err = dir.emit(app, false);
    assert!(
        err["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .contains("one matching model value")
    );
}

#[test]
fn native_template_capabilities_match_the_binding_contract() {
    let output = invoke(&root(), &["capabilities"], true);
    let view = &output["rustView"];
    assert_eq!(view["tasks"]["checkpoint"], "awaitTasks");
    assert!(
        output["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "awaitTasks")
    );
    assert_eq!(view["componentRoot"]["vShow"], true);
    assert_eq!(view["componentRoot"]["declaredPropsAndEventsFirst"], true);
    assert_eq!(
        view["radio"]["binding"],
        serde_json::json!(["String", "i32"])
    );
    assert_eq!(view["classBindings"]["scopedStringTokens"], true);
    assert_eq!(view["limits"]["automaticUpdateEvents"], true);
    assert!(view.get("scriptAdapter").is_none());
    assert_eq!(view["viewEdits"]["requiresRegisteredBehavior"], true);
    assert_eq!(view["viewEdits"]["rustCompilation"], false);
    assert_eq!(view["viewEdits"]["linking"], false);
}

#[test]
fn task_context_is_injected_only_into_actions_and_is_not_a_template_operand() {
    let dir = Fixture::new();
    let source = r#"<template><window><button @click="begin(7)">Run</button></window></template>
<script lang="rust">
type State = i32;
fn begin(s: &mut State, work: &mut Tasks<State>, n: i32) {
    *s = n;
    let _ = work.after("set", 50, move |s| *s = n + 1);
}
</script>"#;
    dir.emit(source, true);
    for invalid in [
        "&Tasks<State>",
        "&mut Tasks<i32>",
        "&mut Tasks<State>, second: &mut Tasks<State>",
    ] {
        let reply = dir.emit(&source.replace("&mut Tasks<State>", invalid), false);
        assert!(
            reply["diagnostics"][0]["message"]
                .as_str()
                .unwrap()
                .contains("Tasks<State>")
        );
    }
    dir.emit(&source.replace("begin(7)", "begin(7, 8)"), false);
}

#[test]
fn rust_component_root_bindings_and_radio_values_are_checked() {
    let dir = Fixture::new();
    let app = include_str!("fixtures/rust/bindings/App.rv");
    let action = include_str!("fixtures/rust/bindings/Action.rv");
    fs::write(dir.0.join("Action.rv"), action).unwrap();
    fs::write(
        dir.0.join("Panel.rv"),
        include_str!("fixtures/rust/bindings/Panel.rv"),
    )
    .unwrap();
    let base = dir.emit(app, true);
    for (from, to, expected) in [
        (":value=\"item.id\"", "", "exactly one radio"),
        (
            ":value=\"item.id\"",
            ":value=\"item.locked\"",
            "string or i32",
        ),
        (
            ":value=\"item.id\"",
            ":value=\"item.name\"",
            "writable String",
        ),
        (
            ":value=\"item.id\"",
            "value=\"A\" :value=\"item.id\"",
            "already defined",
        ),
        (
            ":value=\"item.id\"",
            ":value=\"item.id\" v-bind=\"{value: item.id}\"",
            "exactly one radio",
        ),
        (
            "type=\"radio\" :aria-label=\"item.name\"",
            "type=\"checkbox\" :aria-label=\"item.name\"",
            "boolean v-model",
        ),
        ("v-show=\"visible\"", "v-show=\"count\"", "count"),
        ("v-show=\"visible\"", "v-show=\"status\"", "Bool"),
        ("id=\"trigger\"", "ref=\"trigger\"", "component refs"),
        ("id=\"trigger\"", "typo=\"trigger\"", "Unknown prop typo"),
        (
            "id=\"trigger\"",
            "@update:modelValue=\"toggle\"",
            "automatic @update",
        ),
        ("[tone, wide", "[visible, wide", "String"),
        (
            ":class=\"[tone, wide ? { bold: true } : 'bold']\"",
            ":class=\"{stack: visible}\"",
            "flex-direction",
        ),
    ] {
        let source = app.replace(from, to);
        assert_ne!(source, app);
        let result = dir.emit(&source, false);
        let diagnostic = &result["diagnostics"][0];
        assert_eq!(diagnostic["code"], "RV9001", "{from} {to}");
        assert!(
            diagnostic["message"].as_str().unwrap().contains(expected),
            "{to} {diagnostic}"
        );
    }
    let changed = dir.emit(
        &app.replace("width + 'px'", "(width + 10) + 'px'")
            .replace("item.id\" :disabled", "item.id + 1\" :disabled")
            .replace("v-show=\"visible\"", "v-show=\"visible && !locked\""),
        true,
    );
    assert_eq!(base["rust"], changed["rust"]);
    assert_ne!(base["view"], changed["view"]);
    let conflict = action
        .replace("<button ", "<button @click=\"tap()\" ")
        .replace(
            "</script>",
            "impl State { fn tap(&mut self) {} }\n</script>",
        );
    fs::write(dir.0.join("Action.rv"), &conflict).unwrap();
    // Fallthrough and a root listener belong to separate declarations.
    // LiveParent covers their order and stopImmediatePropagation at runtime.
    let combined = dir.emit(app, true);
    assert_eq!(combined["requiresVm"], false);
    assert_ne!(combined["view"], base["view"]);
    // Duplicate attributes on a single element remain invalid.
    let duplicate = dir.emit(
        &app.replace(
            "@click=\"resize()\"",
            "@click=\"resize()\" @click=\"toggle()\"",
        ),
        false,
    );
    assert!(!duplicate["diagnostics"].as_array().unwrap().is_empty());
    // The same names are valid as a declared input and output. They must
    // stay on the component rather than overwriting the native listener.
    fs::write(
        dir.0.join("Action.rv"),
        conflict
            .replace(
                "fn tap(&mut self) {}",
                "fn tap(&mut self) -> Emit { Emit::Click }",
            )
            .replace(
                "</script>",
                "struct Props { disabled: bool }\nenum Emit { Click }\n</script>",
            ),
    )
    .unwrap();
    assert_eq!(dir.emit(app, true)["requiresVm"], false);
    fs::write(dir.0.join("Inner.rv"), action).unwrap();
    fs::write(dir.0.join("Action.rv"),
        "<template><Inner/></template><script lang=\"rust\">use crate::views::Inner; type State=i32;</script>").unwrap();
    assert_eq!(dir.emit(app, true)["requiresVm"], false);
}

#[test]
fn default_entry_prefers_rv_and_keeps_both_older_extensions() {
    let dir = Fixture::new();
    for file in ["App.ruvue", "App.vue", "App.rv"] {
        fs::write(dir.0.join(file), format!("<template><window title=\"{file}\"/></template><script lang=\"rust\">type State=i32;</script>")).unwrap();
        let v = invoke(&dir.0, &["emit"], true);
        assert_eq!(v["view"]["title"], file);
    }
}

#[test]
#[ignore = "Builds native list, component, controlled and keyed editor hosts"]
fn native_task_scenarios() {
    for (folder, count) in [
        ("examples/rust-tasks", 21),
        ("examples/rust-jobs", 50),
        ("apps/cli/tests/fixtures/rust/row", 10),
        ("apps/cli/tests/fixtures/rust/nested", 42),
        ("apps/cli/tests/fixtures/rust/complex", 26),
        ("apps/cli/tests/fixtures/rust/bindings", 48),
        ("apps/cli/tests/fixtures/rust/controlled", 59),
        ("apps/cli/tests/fixtures/rust/local-model", 9),
        ("apps/cli/tests/fixtures/rust/optional", 14),
        ("apps/cli/tests/fixtures/rust/public-names", 6),
        ("apps/cli/tests/fixtures/rust/float-ports", 4),
        ("apps/cli/tests/fixtures/rust/lifecycle", 24),
        ("apps/cli/tests/fixtures/rust/context", 5),
        ("apps/cli/tests/fixtures/rust/refs", 12),
    ] {
        let dir = root().join(folder);
        for (theme, scale) in [("light", "1"), ("light", "2"), ("dark", "1"), ("dark", "2")] {
            let v = invoke(
                &dir,
                &[
                    "test",
                    "App.rv",
                    "--scenario",
                    "test.json",
                    "--theme",
                    theme,
                    "--scale",
                    scale,
                ],
                true,
            );
            let case = format!("{folder} {theme} {scale}x");
            assert_eq!(v["steps"].as_array().unwrap().len(), count, "{case}");
            assert_eq!(v["behavior"], "rust", "{case}");
            assert_eq!(v["engine"], "native", "{case}");
            assert_eq!(v["requiresVm"], false, "{case}");
            assert_eq!(v["diagnostics"], serde_json::json!([]), "{case}");
        }
    }
    let composition = invoke(
        &root().join("apps/cli/tests/fixtures/rust/controlled"),
        &["test", "App.rv", "--scenario", "composition.json"],
        true,
    );
    assert_eq!(composition["steps"].as_array().unwrap().len(), 25);
    assert_eq!(composition["diagnostics"], serde_json::json!([]));
    let tree = invoke(
        &root().join("apps/cli/tests/fixtures/rust/nested"),
        &["tree", "App.rv"],
        true,
    );
    let rows = tree["elements"].as_array().unwrap();
    let y = |name: &str| {
        rows.iter().find(|e| e["label"] == name).unwrap()["bounds"]["y"]
            .as_f64()
            .unwrap()
    };
    let labels = [
        "A has 2", "Edit A1", "A1 tag", "Edit A2", "A2 tag", "A end", "B has 2", "Edit B1", "B end",
    ];
    assert!(labels.windows(2).all(|pair| y(pair[0]) < y(pair[1])));
    assert!(
        tree["structure"]
            .as_array()
            .unwrap()
            .iter()
            .all(|node| node["type"] != "template")
    );
    let dir = Fixture::new();
    fs::write(
        dir.0.join("Tally.vue"),
        include_str!("fixtures/rust/nested/Tally.vue"),
    )
    .unwrap();
    let duplicate = include_str!("fixtures/rust/nested/App.rv").replace(
        "vec![\"tag\".into()]",
        "vec![\"tag\".into(),\"tag\".into()]",
    );
    fs::write(dir.0.join("App.rv"), duplicate).unwrap();
    let error = invoke(&dir.0, &["tree", "App.rv"], false);
    assert!(
        error["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .contains("duplicate key tag")
    );
    let bad = r#"<template><window><text v-for="item in items" :key="item">{{item}}</text></window></template>
<script lang="rust">
struct State {items:Vec<String>}
fn init()->State{ State{items:vec!["x".into(),"x".into()]} }
</script>"#;
    fs::write(dir.0.join("App.rv"), bad).unwrap();
    let v = invoke(&dir.0, &["tree", "App.rv"], false);
    assert!(
        v["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .contains("duplicate key")
    );
}

#[test]
#[ignore = "builds a native Rust viewport with interactive child components"]
fn native_window_reference() {
    let fixture = Fixture::new();
    let source = root().join("apps/cli/tests/fixtures/rust/viewport");
    for (src, dest) in [
        ("Interaction.rv", "App.rv"),
        ("InteractionRow.rv", "InteractionRow.rv"),
    ] {
        fs::copy(source.join(src), fixture.0.join(dest)).unwrap();
    }
    let steps: Value =
        serde_json::from_slice(&fs::read(source.join("interaction.json")).unwrap()).unwrap();
    let frames = measure_options(&fixture.0, steps.clone(), true, true);
    let all = measure_options(&fixture.0, steps, false, true);
    assert_eq!(frames.len(), all.len());
    for (a, b) in frames.iter().zip(all.iter()) {
        for field in ["frame", "elements", "events", "window"] {
            assert_eq!(a[field], b[field], "{field}");
        }
    }
    assert!(frames.iter().any(|f| f["window"]["captured"].is_number()));
    assert!(
        frames
            .iter()
            .any(|f| f["window"]["scroll"][0]["offset"] == 24.0)
    );
    let first = |i: usize| {
        frames[i]["elements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["role"] == "Button" && e["label"] == "Row 1")
            .unwrap()["id"]
            .clone()
    };
    assert_eq!(first(0), first(4));
    assert_ne!(first(0), first(frames.len() - 1));
}

#[test]
#[ignore = "builds the ordinary Rust host for the isolated window experiment"]
fn native_list_static_rows() {
    let fixture = Fixture::new();
    let source = root().join("apps/cli/tests/fixtures/rust/viewport");
    fs::copy(source.join("Static.rv"), fixture.0.join("App.rv")).unwrap();
    fs::copy(source.join("StaticRow.rv"), fixture.0.join("StaticRow.rv")).unwrap();
    let steps: Value =
        serde_json::from_slice(&fs::read(source.join("static.json")).unwrap()).unwrap();
    let frames = measure_native(&fixture.0, steps);
    assert_eq!(frames.len(), 27);
    for i in [3, 5, 10, 12] {
        assert_eq!(frames[i]["trace"]["mounted"], 0);
        assert_eq!(frames[i]["trace"]["disposed"], 0);
    }
    assert_eq!(frames[19]["trace"]["disposed"], 1000);
    assert_eq!(frames[21]["trace"]["mounted"], 10);
    assert_eq!(frames[0]["frame"], frames[22]["frame"]);
}

#[test]
#[ignore = "builds and drives a native Rust component host"]
fn native_list_viewport() {
    let fixture = Fixture::new();
    let source = root().join("apps/cli/tests/fixtures/rust/viewport");
    for file in ["App.rv", "Row.rv"] {
        fs::copy(source.join(file), fixture.0.join(file)).unwrap();
    }
    let steps: Value =
        serde_json::from_slice(&fs::read(source.join("test.json")).unwrap()).unwrap();
    let all = measure_collection(&fixture.0, steps.clone(), false);
    let fast = measure_collection(&fixture.0, steps, true);
    for (step, (before, after)) in all.iter().zip(&fast).enumerate() {
        for field in ["frame", "elements", "events", "pixels"] {
            assert_eq!(before[field], after[field], "step {step} {field}");
        }
        for count in ["mounted", "disposed"] {
            assert_eq!(after["trace"][count], 0);
        }
    }
    let row = |i: usize| {
        fast[i]["elements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["role"] == "Button" && e["label"] == "Row 1")
            .unwrap()
    };
    assert_eq!(row(0)["id"], row(15)["id"]);
    assert_eq!(row(0)["key"], row(15)["key"]);
    assert_ne!(fast[19]["frame"], fast[20]["frame"]);
    // Entering and leaving an automatic stacking context can reorder descendants.
    for i in 19..=20 {
        let entry = &fast[i];
        assert_eq!(all[i]["trace"]["collected"], 4005);
        assert_eq!(all[i]["trace"]["culledRoots"], 0);
        assert!(entry["pixels"].as_u64().unwrap() > 0);
        // Navigation retains the button path but skips one leaf per offscreen row.
        assert_eq!(entry["trace"]["culledRoots"], 990);
        assert_eq!(entry["trace"]["collected"], 4005 - 990);
    }
    // In a persistent opacity layer both transitions must remain paint-only.
    let app = fs::read_to_string(source.join("App.rv")).unwrap();
    let stable = app.replace(".top { height:", ".top { opacity: 0.9; height:");
    assert_ne!(stable, app);
    fs::write(fixture.0.join("App.rv"), stable).unwrap();
    let steps: Value =
        serde_json::from_slice(&fs::read(source.join("test.json")).unwrap()).unwrap();
    // Off-screen controls participate in keyboard navigation. Isolate the
    // collection optimization in a second paired run without navigation.
    let control = measure_config(&fixture.0, steps.clone(), false, false, false);
    let painted = measure_config(&fixture.0, steps, true, false, false);
    for (before, after) in control.iter().zip(&painted) {
        for field in ["frame", "elements", "events", "pixels"] {
            assert_eq!(before[field], after[field]);
        }
    }
    assert_ne!(painted[19]["frame"], painted[20]["frame"]);
    for entry in &painted[19..=20] {
        assert!(entry["pixels"].as_u64().unwrap() > 0);
        assert_eq!(entry["trace"]["collected"], 0);
        assert_eq!(entry["trace"]["layoutPasses"], 0);
    }
    for (i, skipped) in [
        (4, 989),
        (6, 989),
        (9, 980),
        (12, 990),
        (13, 990),
        (14, 980),
    ] {
        assert_eq!(all[i]["trace"]["collected"], 4005);
        assert_eq!(all[i]["trace"]["culledRoots"], 0);
        assert_eq!(painted[i]["trace"]["culledRoots"], skipped);
        assert_eq!(painted[i]["trace"]["collected"], 4005 - 3 * skipped);
    }
}

#[test]
fn nested_event_target_compiles_on_the_cli_main_stack() {
    let fixture = Fixture::new();
    let source = format!(
        r#"<script lang="rust">
#[derive(Default)] struct State {{}}
impl State {{fn choose(&mut self){{}}}}
</script>
<template><window>{}<button @click="choose()">Select</button>{}</window></template>"#,
        "<div>".repeat(40),
        "</div>".repeat(40)
    );
    fixture.emit(&source, true);
}
