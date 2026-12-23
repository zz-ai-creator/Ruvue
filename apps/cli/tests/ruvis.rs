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
fn cli(dir: &Path, args: &[&str], ok: bool) -> Value {
    let r = Command::new(env!("CARGO_BIN_EXE_ruvue"))
        .current_dir(dir)
        .args(args)
        .arg("--json")
        .env("RUVUE_CACHE_DIR", root().join("target/ruvue"))
        .output()
        .unwrap();
    let result: Value = serde_json::from_slice(&r.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&r.stderr)));
    assert_eq!(r.status.success(), ok, "{args:?} {result}");
    assert_eq!(result["ok"], ok);
    result
}

#[test]
fn ruvis_selection_diagnostics_and_template() {
    let dir = std::env::temp_dir().join(format!(
        "ruvue-ruvis-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    cli(
        &root(),
        &[
            "new",
            dir.to_str().unwrap(),
            "--backend",
            "ruvis",
            "--lang",
            "js",
        ],
        true,
    );
    let d = cli(&dir, &["context"], true);
    assert_eq!(d["backend"], "ruvis");
    assert_eq!(d["engine"], "quickjs");
    assert!(
        cli(&dir, &["emit"], true)["rust"]
            .as_str()
            .unwrap()
            .contains("run_with_frame")
    );
    cli(&dir, &["check", "--engine", "native"], false);
    fs::write(
        dir.join("src/App.rv"),
        "<template><window>\n<Bad/></window></template>",
    )
    .unwrap();
    assert_eq!(cli(&dir, &["check"], false)["diagnostics"][0]["line"], 2);
    fs::write(dir.join("src/App.rv"), "<template><window/></template>").unwrap();
    assert_eq!(cli(&dir, &["ir"], true)["engine"], "native");
    cli(&dir, &["check", "--backend", "bad"], false);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "Requires the Ruvis desktop development crate"]
fn shared_cache_and_scenarios() {
    let examples = root().join("crates/ruvue-backend-ruvis/examples");
    for (entry, steps) in [
        ("Layout", 9),
        ("Settings", 9),
        ("Recorder", 13),
        ("Styles", 21),
        ("Components", 17),
        ("Contracts", 8),
        ("Bindings", 35),
        ("Responsive", 12),
        ("Automation", 52),
        ("Instances", 22),
        ("Layout", 9),
    ] {
        let result = cli(
            &examples,
            &[
                "test",
                &format!("{entry}.rv"),
                "--backend",
                "ruvis",
                "--scenario",
                &format!("{}.json", entry.to_lowercase()),
            ],
            true,
        );
        assert_eq!(result["steps"].as_array().unwrap().len(), steps);
    }
    let fail = cli(
        &examples,
        &[
            "test",
            "Layout.rv",
            "--backend",
            "ruvis",
            "--scenario",
            "settings.json",
        ],
        false,
    );
    assert!(
        fail["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .contains("Step 1")
    );
    let png = root().join("target/ruvue/test-layout.png");
    let render = cli(
        &examples,
        &[
            "render",
            "Layout.rv",
            "--backend",
            "ruvis",
            "--scale",
            "1.25",
            "--output",
            png.to_str().unwrap(),
        ],
        true,
    );
    assert_eq!(render["width"], 925);
    assert_eq!(&fs::read(png).unwrap()[..8], b"\x89PNG\r\n\x1a\n");
    let tree = cli(
        &examples,
        &["tree", "Settings.rv", "--backend", "ruvis"],
        true,
    );
    assert!(
        tree["elements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["role"] == "TextInput" && n["value"] == "Alex")
    );
    for cmd in ["run", "preview"] {
        cli(
            &examples,
            &[cmd, "Hello.rv", "--backend", "ruvis", "--smoke"],
            true,
        );
    }
}

#[test]
#[ignore = "Requires the Ruvis desktop development crate and both script engines"]
fn integer_models_reject_invalid_writes_before_mutation() {
    let fixture = root().join("crates/ruvue-backend-ruvis/tests/fixtures/numeric");
    for engine in ["quickjs", "v8"] {
        let result = cli(
            &fixture,
            &[
                "test",
                "Numeric.rv",
                "--backend",
                "ruvis",
                "--engine",
                engine,
                "--scenario",
                "numbers.json",
            ],
            true,
        );
        assert_eq!(result["steps"].as_array().unwrap().len(), 3);
    }
}

#[test]
#[ignore = "Requires the Ruvis desktop development crate and both script engines"]
fn nested_refs_are_scoped_to_the_owner() {
    let dir = root().join("crates/ruvue-backend-ruvis/tests/fixtures/nested");
    for engine in ["quickjs", "v8"] {
        let data = cli(
            &dir,
            &[
                "test",
                "Nested.rv",
                "--backend",
                "ruvis",
                "--scenario",
                "nested.json",
                "--engine",
                engine,
            ],
            true,
        );
        assert_eq!(data["steps"].as_array().unwrap().len(), 9);
    }
}

#[test]
fn scenario_discovery_matches_the_example() {
    let info = cli(&root(), &["capabilities", "--backend", "ruvis"], true);
    assert!(
        info["components"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "useId")
    );
    let protocol = &info["scenario"];
    let examples = protocol["examples"].as_object().unwrap();
    assert_eq!(protocol["version"], 1);
    assert_eq!(examples.len(), info["actions"].as_array().unwrap().len());
    let scenario: Value = serde_json::from_str(include_str!(
        "../../../crates/ruvue-backend-ruvis/examples/automation.json"
    ))
    .unwrap();
    for step in scenario["steps"].as_array().unwrap() {
        let action = step.as_object().unwrap().keys().next().unwrap();
        assert!(examples.contains_key(action), "{action}");
    }
}

#[test]
#[ignore = "Requires Ruvis and both script engines"]
fn automation_reports_events_and_first_failure() {
    use serde_json::json;
    let dir = root().join("crates/ruvue-backend-ruvis/examples");
    let path = root().join(format!("target/automation-{}.json", std::process::id()));
    let run = |engine: &str, scenario: &str, ok| {
        cli(
            &dir,
            &[
                "test",
                "Automation.rv",
                "--backend",
                "ruvis",
                "--engine",
                engine,
                "--scenario",
                scenario,
            ],
            ok,
        )
    };
    let mut observed = None;
    for engine in ["quickjs", "v8"] {
        let data = run(engine, "automation.json", true);
        assert_eq!(data["version"], 1);
        assert_eq!(data["events"][0]["name"], "pressed");
        assert_eq!(data["steps"][2]["semantics"]["role"], "TextInput");
        if let Some(prev) = observed.replace(data["events"].clone()) {
            assert_eq!(prev, data["events"]);
        }
    }
    let replay = |app: &str, steps: Value, ok: bool| {
        fs::write(&path, steps.to_string()).unwrap();
        cli(
            &dir,
            &[
                "test",
                app,
                "--backend",
                "ruvis",
                "--scenario",
                path.to_str().unwrap(),
            ],
            ok,
        )
    };
    replay(
        "Recorder.rv",
        json!([
            {"focus":"Session details"},{"key":"Enter"},{"assertVisible":"Close"},
            {"key":"Escape"},{"assertHidden":"Close"},{"assertFocused":"Session details"}
        ]),
        true,
    );
    replay(
        "Contracts.rv",
        json!([
            {"click":"Step"},
            {"assertEvents":[{"name":"update:count","args":[1]}, {"name":"update:modelValue","args":["Changed"]}]}
        ]),
        true,
    );
    replay(
        "Contracts.rv",
        json!([
            {"click":"Step"},{"assertEvents":["update:modelValue","update:count"]}
        ]),
        false,
    );
    for bad in [
        json!({"keyUp":"Control"}),
        json!({"assertEvents":["pressed"]}),
        json!({"assertSemantics":{"label":"Save","disabled":true}}),
        json!({"assertBounds":{"label":"Save","width":0}}),
        json!({"assertStyle":{"label":"Save","invalid":null}}),
        json!({"ime":{"commit":"x","cancel":true}}),
        json!({"foo":1,"bar":2}),
    ] {
        fs::write(
            &path,
            json!([{"focus":"User name"},bad,{"click":"Save"}]).to_string(),
        )
        .unwrap();
        let data = run("quickjs", path.to_str().unwrap(), false);
        assert_eq!(data["diagnostics"][0]["step"], 2);
        assert_eq!(data["steps"].as_array().unwrap().len(), 2);
        assert_eq!(data["events"], json!([]));
    }
    fs::write(&path, r#"{"version":2,"steps":[{"click":"Save"}]}"#).unwrap();
    run("quickjs", path.to_str().unwrap(), false);
    fs::remove_file(path).unwrap();
}

#[test]
#[ignore = "Requires current Ruvis and both script engines"]
fn web_keyboard_and_pointer_routes() {
    let backend = root().join("crates/ruvue-backend-ruvis");
    let dir = backend.join("tests/fixtures/key-route");
    for engine in ["quickjs", "v8"] {
        // The pinned renderer rejects anonymous separators. Keep the diagnostic
        // covered independently of the successful menu navigation scenario.
        let temp = root()
            .join("target")
            .join(format!("menu-{}", std::process::id()));
        fs::create_dir_all(&temp).unwrap();
        let source = fs::read_to_string(dir.join("Menu.rv")).unwrap();
        fs::write(
            temp.join("Menu.rv"),
            source.replace(r#" aria-label="Divider""#, ""),
        )
        .unwrap();
        fs::copy(dir.join("menu.json"), temp.join("menu.json")).unwrap();
        let rejected = cli(
            &temp,
            &[
                "test",
                "Menu.rv",
                "--engine",
                engine,
                "--scenario",
                "menu.json",
            ],
            false,
        );
        assert!(
            rejected["diagnostics"][0]["message"]
                .as_str()
                .unwrap()
                .contains("Unnamed separator requires unnamed-separator=1")
        );
        for (app, file) in [
            ("App.rv", "keys.json"),
            ("Fields.rv", "fields.json"),
            ("FieldRefs.rv", "field-refs.json"),
            ("SwitchChange.rv", "switch-change.json"),
            ("GroupLabel.rv", "group-label.json"),
            ("RecordList.rv", "record-list.json"),
            ("Previous.rv", "previous.json"),
            ("Spin.rv", "spin.json"),
            ("ControlledEditor.rv", "controlled-editor.json"),
            ("ToggleButton.rv", "toggle-button.json"),
            ("Modality.rv", "modality.json"),
            ("Alert.rv", "alert.json"),
            ("Typing.rv", "typing.json"),
            ("RoleLookup.rv", "role-lookup.json"),
            ("HiddenLabel.rv", "hidden-label.json"),
            ("HiddenName.rv", "hidden-name.json"),
            ("SlotChain.rv", "slot-chain.json"),
            ("Checked.rv", "checked.json"),
            ("Groups.rv", "groups.json"),
            ("TabFocus.rv", "tab-focus.json"),
            ("AutoPopover.rv", "auto-popover.json"),
            ("Hint.rv", "hint.json"),
            ("Modal.rv", "modal.json"),
            ("PointerGroup.rv", "pointer-group.json"),
            ("Edges.rv", "edges.json"),
            ("Breadcrumb.rv", "breadcrumb.json"),
            ("../array-model/App.rv", "../array-model/arrays.json"),
            ("../controlled/Locked.rv", "../controlled/locked.json"),
            ("../controlled/App.rv", "../controlled/states.json"),
            ("Menu.rv", "menu.json"),
            ("Submenu.rv", "submenu.json"),
            ("Disclosure.rv", "disclosure.json"),
            ("Width.rv", "width.json"),
            ("RoundedClip.rv", "rounded-clip.json"),
            ("../context/App.rv", "../context/context.json"),
            ("Overlay.rv", "overlay.json"),
            ("../../../examples/Automation.rv", "button.json"),
        ] {
            for scale in ["1", "2"] {
                let data = cli(
                    &dir,
                    &[
                        "test",
                        app,
                        "--backend",
                        "ruvis",
                        "--engine",
                        engine,
                        "--scale",
                        scale,
                        "--scenario",
                        file,
                    ],
                    true,
                );
                if app == "SwitchChange.rv" {
                    let events = data["events"].as_array().unwrap();
                    assert_eq!(events.len(), 4);
                    for pair in events.as_chunks::<2>().0 {
                        assert_eq!(pair[0]["name"], "update:modelValue");
                        assert_eq!(pair[1]["name"], "change");
                        for event in pair {
                            assert_eq!(event["args"], serde_json::json!([true]));
                        }
                    }
                }
                if app == "GroupLabel.rv" {
                    let group = &data["steps"][7]["semantics"];
                    assert_eq!(group["role"], "RadioGroup");
                    assert_eq!(group["name"], "Format");
                    assert_eq!(group["labelledBy"], "caption");
                    assert_eq!(group["description"], "Choose one");
                    assert_eq!(group["focused"], false);
                    assert!(data["events"].as_array().unwrap().is_empty());
                }
                if app == "Typing.rv" {
                    assert_eq!(data["steps"][1]["layoutBounds"]["width"], 133.25);
                }
                assert!(
                    data["steps"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|s| s["ok"] == true)
                );
            }
        }
    }
}

#[test]
#[ignore = "Builds and runs a generated Ruvis application"]
fn taffy_layout_geometry() {
    let source = "crates/ruvue-backend-ruvis/tests/fixtures/parity/Tracks.rv";
    let tree = cli(&root(), &["tree", source, "--backend", "ruvis"], true);
    let nodes = tree["elements"].as_array().unwrap();
    for (index, expected) in [
        (2, [0, 0, 180, 30]),
        (3, [60, 30, 120, 50]),
        (4, [180, 80, 60, 40]),
        (5, [0, 120, 119, 56]),
        (6, [11, 127, 100, 40]),
        (7, [0, 176, 100, 60]),
        (8, [0, 176, 90, 50]),
    ] {
        for (key, value) in ["x", "y", "width", "height"].into_iter().zip(expected) {
            assert_eq!(
                nodes[index]["bounds"][key].as_f64(),
                Some(f64::from(value)),
                "element {index} {key}"
            );
        }
    }
}

#[test]
#[ignore = "Builds and runs a generated Ruvis application"]
fn float_clear_legacy_alignment_and_balanced_lines() {
    let source = "crates/ruvue-backend-ruvis/tests/fixtures/parity/Flow.rv";
    let tree = cli(&root(), &["tree", source, "--backend", "ruvis"], true);
    let nodes = tree["elements"].as_array().unwrap();
    let position = |index: usize| {
        let b = &nodes[index]["bounds"];
        [b["x"].as_f64().unwrap(), b["y"].as_f64().unwrap()]
    };
    assert_eq!([2, 3, 4].map(position), [[0., 0.], [140., 0.], [0., 30.]]);
    assert_eq!(
        [6, 8, 10].map(position),
        [[0., 50.], [80., 100.], [160., 150.]]
    );
    assert_eq!(
        [12, 13, 14, 15].map(position),
        [[0., 200.], [50., 200.], [100., 200.], [0., 210.]]
    );
    assert_eq!(
        [17, 18, 19, 20].map(position),
        [[0., 240.], [50., 240.], [0., 250.], [50., 250.]]
    );
    assert_eq!(
        [22, 23, 24, 25].map(position),
        [[0., 290.], [50., 290.], [0., 280.], [50., 280.]]
    );
}

#[test]
#[ignore = "Builds and runs a generated Ruvis application"]
fn wrapping_text_uses_the_full_block_width_beside_a_float() {
    let entry = "crates/ruvue-backend-ruvis/tests/fixtures/parity/FloatText.rv";
    for scale in ["1", "2"] {
        let tree = cli(
            &root(),
            &["tree", entry, "--backend", "ruvis", "--scale", scale],
            true,
        );
        let text = &tree["elements"][2];
        assert_eq!(text["type"], "text");
        assert_eq!(text["bounds"]["x"], 0.0);
        assert_eq!(text["bounds"]["width"], 200.0);
    }
}

#[test]
#[ignore = "Builds and runs a generated Ruvis application"]
fn a_heading_does_not_hide_an_action_with_the_same_label() {
    let dir = std::env::temp_dir().join(format!(
        "ruvue-action-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    fs::write(
        dir.join("App.rv"),
        r#"<script setup>
const count = ref(0)
function open(){ count.value++ }
</script>
<template><window><div class="page">
<button class="action" aria-label="Fields" @click="open">Fields</button>
<text>Fields</text>
<text>{{ count }}</text>
</div></window></template>
<style scoped>.page { display: flex; flex-direction: column; gap: 8px; } .action { display: flex; }</style>"#,
    )
    .unwrap();
    fs::write(
        dir.join("test.json"),
        r#"[{"click":"Fields"},{"assertVisible":"1"}]"#,
    )
    .unwrap();
    cli(&dir, &["test", "--scenario", "test.json"], true);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "Requires Ruvis layout-boxes 1 and both script engines"]
fn resize_observers_follow_visibility_and_mount_lifetime() {
    let dir = root().join("crates/ruvue-backend-ruvis/tests/fixtures/layout-events");
    let scenario: Vec<Value> =
        serde_json::from_slice(&fs::read(dir.join("layout.json")).unwrap()).unwrap();
    assert!(!scenario.is_empty());
    for engine in ["quickjs", "v8"] {
        for scale in ["1", "2"] {
            let result = cli(
                &dir,
                &[
                    "test",
                    "App.rv",
                    "--engine",
                    engine,
                    "--scale",
                    scale,
                    "--scenario",
                    "layout.json",
                ],
                true,
            );
            let steps = result["steps"].as_array().unwrap();
            assert_eq!(steps.len(), scenario.len());
            assert!(steps.iter().all(|step| step["ok"] == true));
        }
    }
}

#[test]
#[ignore = "Requires Ruvis image-layout v1 and both script engines"]
fn image_geometry_events_and_recovery() {
    let dir = root().join("examples/images");
    for engine in ["quickjs", "v8"] {
        for scale in ["1", "2"] {
            let options = ["--engine", engine, "--scale", scale];
            let mut tree = vec!["tree", "App.rv"];
            tree.extend(options);
            let output = cli(&dir, &tree, true);
            let nodes = output["elements"].as_array().unwrap();
            for (label, width) in [("Mark", 80.), ("Preview", 40.)] {
                let image = nodes.iter().find(|n| n["label"] == label).unwrap();
                assert_eq!(image["role"], "Image");
                assert_eq!(image["layoutBounds"]["width"], width);
                assert_eq!(image["layoutBounds"]["height"], width / 2.);
            }
            let mut scenario = vec!["test", "App.rv", "--scenario", "smoke.json"];
            scenario.extend(options);
            assert_eq!(
                cli(&dir, &scenario, true)["steps"]
                    .as_array()
                    .unwrap()
                    .len(),
                5
            );
        }
    }
}

#[test]
#[ignore = "Builds shared and specialized hosts against a development Ruvis checkout"]
fn development_documents_are_isolated_and_equivalent() {
    use std::io::Write;
    use std::process::Stdio;
    let dir = root();
    let run = |entry: &str, selection: &str, cmd: &str, options: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_ruvue"))
            .current_dir(&dir)
            .env("RUVUE_DEV_HOST", selection)
            .env("RUVUE_CACHE_DIR", dir.join("target/ruvue"))
            .env_remove("RUVUE_OUTPUT_DIR")
            .args([cmd, entry, "--json"])
            .args(options)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    let counter = "examples/counter/Counter.rv";
    let first = run(counter, "required", "tree", &[]);
    let edited = run("examples/layouts/LayoutDemo.rv", "required", "tree", &[]);
    assert_eq!(first["execution"], "shared");
    assert_eq!(first["executable"], edited["executable"]);
    assert_ne!(first["elements"], edited["elements"]);
    assert_eq!(edited["cached"], true);
    for (entry, scenario) in [
        (counter, "examples/counter/smoke.json"),
        ("examples/images/App.rv", "examples/images/smoke.json"),
    ] {
        let shared = run(entry, "required", "test", &["--scenario", scenario]);
        let compiled = run(entry, "off", "test", &["--scenario", scenario]);
        assert_eq!(shared["steps"], compiled["steps"]);
        assert_eq!(shared["events"], compiled["events"]);
        assert_eq!(shared["executable"], first["executable"]);
        assert_eq!(compiled["execution"], "compiled");
    }
    let again = run(counter, "required", "tree", &[]);
    assert_eq!(first["elements"], again["elements"]);
    assert_eq!(
        first["elements"],
        run(counter, "off", "tree", &[])["elements"]
    );
    let mut child = Command::new(first["executable"].as_str().unwrap())
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(br#"{"version":999}"#)
        .unwrap();
    let failed = child.wait_with_output().unwrap();
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("Incompatible development IR"));
}

#[test]
#[ignore = "Requires the Ruvis desktop development crate and both script engines"]
fn keyed_clicks_and_component_events_follow_current_rows() {
    let dir = root().join("crates/ruvue-backend-ruvis/tests/fixtures/loop-events");
    for engine in ["quickjs", "v8"] {
        let data = cli(
            &dir,
            &[
                "test",
                "Rows.rv",
                "--backend",
                "ruvis",
                "--scenario",
                "rows.json",
                "--engine",
                engine,
            ],
            true,
        );
        assert_eq!(data["steps"].as_array().unwrap().len(), 12);
    }
}

#[test]
#[ignore = "Requires Ruvis surface-layout and layout-boxes v1 and both engines"]
fn surface_layout_follows_css_without_native_window() {
    let dir = root().join("examples/surface");
    for engine in ["quickjs", "v8"] {
        for scale in ["1", "2"] {
            let tree = cli(
                &dir,
                &["tree", "App.rv", "--engine", engine, "--scale", scale],
                true,
            );
            let node = tree["elements"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["type"] == "surface")
                .unwrap();
            let geometry = &node["surface"];
            assert_eq!(geometry["intrinsic"], serde_json::json!([1920.0, 1080.0]));
            assert_eq!(geometry["fitted"][2], 600.0);
            assert_eq!(geometry["fitted"][3], 337.5);
            assert_eq!(geometry["pixels"][2], if scale == "1" { 600 } else { 1200 });
            assert_eq!(geometry["visible"], true);
        }
    }
}

#[test]
#[ignore = "Requires Ruvis surface bitmap support and both script engines"]
fn bitmap_surface_diagnostics_and_rebinding() {
    let dir = root().join("examples/bitmap");
    for engine in ["quickjs", "v8"] {
        for scale in ["1", "2"] {
            let tree = cli(
                &dir,
                &["tree", "App.rv", "--engine", engine, "--scale", scale],
                true,
            );
            let surface = tree["elements"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["type"] == "surface")
                .unwrap();
            assert_eq!(
                surface["surface"]["intrinsic"],
                serde_json::json!([64.0, 36.0])
            );
            assert_eq!(
                surface["surface"]["fitted"],
                serde_json::json!([0.0, 0.0, 320.0, 180.0])
            );
            let flags = &surface["surfaceDiagnostics"];
            assert_eq!(flags["visible"], true);
            assert_eq!(flags["rounded"], true);
            assert_eq!(flags["overlap"], true);
            assert_eq!(flags["occluded"], false);
            let result = cli(
                &dir,
                &[
                    "test",
                    "App.rv",
                    "--engine",
                    engine,
                    "--scale",
                    scale,
                    "--scenario",
                    "smoke.json",
                ],
                true,
            );
            assert_eq!(result["steps"].as_array().unwrap().len(), 5);
        }
    }
}

#[test]
#[ignore = "Requires the desktop Ruvis crate"]
fn window_surface_rejects_ancestor_composition() {
    let dir = root()
        .join("target")
        .join(format!("window-ancestor-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("App.rv"),
        include_str!("../../../examples/surface/App.rv")
            .replace(".page {", ".page { opacity: 0.5;"),
    )
    .unwrap();
    fs::write(
        dir.join("preview.rs"),
        include_str!("../../../examples/surface/preview.rs"),
    )
    .unwrap();
    let result = cli(&dir, &["tree", "App.rv", "--engine", "quickjs"], false);
    assert!(
        result
            .to_string()
            .contains("cannot composite opacity on ancestor"),
        "{result}"
    );
}

#[test]
fn texture_selection_is_explicit() {
    let dir = root().join("examples/texture");
    let c = cli(&dir, &["capabilities"], true);
    assert_eq!(c["texturePresentation"]["optional"], true);
    let invalid = cli(
        &dir,
        &[
            "build",
            "App.rv",
            "--texture-d3d11",
            "--renderer",
            "software",
        ],
        false,
    );
    assert!(invalid.to_string().contains("requires Windows"));
}

#[cfg(windows)]
#[test]
#[ignore = "Requires the texture-enabled Ruvis checkout"]
fn texture_offline_reports_geometry_and_refuses_blank_capture() {
    let dir = root().join("examples/texture");
    let tree = cli(&dir, &["tree", "App.rv", "--texture-d3d11"], true);
    let surface = tree["elements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["type"] == "surface")
        .unwrap();
    assert_eq!(surface["texture"]["pixelsAvailable"], false);
    assert_eq!(
        surface["surface"]["intrinsic"],
        serde_json::json!([64.0, 32.0])
    );
    let file = root().join(format!("target/no-texture-{}.png", std::process::id()));
    let failure = cli(
        &dir,
        &[
            "render",
            "App.rv",
            "--texture-d3d11",
            "--output",
            file.to_str().unwrap(),
        ],
        false,
    );
    assert!(failure.to_string().contains("Texture pixels unavailable"));
    assert!(!file.exists());
}

#[test]
#[ignore = "Builds a preview host and samples its virtual clock"]
fn motion_preference_and_sampling_time() {
    let dir = std::env::temp_dir().join(format!("ruvue-motion-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("App.rv"),
        r#"<template><window width="200px" height="80px">
        <div class="rail"><div class="tile" role="separator" aria-label="Moving"/></div>
    </window></template>
    <style scoped>
    .rail { width: 200px; height: 20px; overflow: hidden; }
    .tile { width: 25%; height: 20px; animation: slide 2s linear infinite; }
    @keyframes slide { from { transform: translateX(-100%); } to { transform: translateX(300%); } }
    @media (prefers-reduced-motion: reduce) { .tile { width: 100%; animation: none; } }
    </style>"#,
    )
    .unwrap();
    let sample = |mode: &str, time: &str| {
        let data = cli(
            &dir,
            &["tree", "App.rv", "--motion", mode, "--advance-ms", time],
            true,
        );
        data["elements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["label"] == "Moving")
            .and_then(|n| n["layoutBounds"]["width"].as_f64())
    };
    assert_eq!(sample("no-preference", "0"), None);
    assert_eq!(sample("no-preference", "500"), Some(50.));
    assert_eq!(sample("no-preference", "2000"), None);
    assert_eq!(sample("reduce", "0"), Some(200.));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "Builds a native Rust window and swaps its view document"]
fn window_navigation_and_editor_sizing() {
    use serde_json::json;
    let dir = root().join(format!("target/window-contract-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let mut host = None;
    for (attribute, end) in [
        ("", Value::Null),
        (" tab-boundary=\"exit\"", Value::Null),
        (" tab-boundary=\"cycle\"", json!("One")),
        (" tab-boundary=\"stop\"", json!("Two")),
    ] {
        fs::write(
            dir.join("App.rv"),
            format!(
                r#"<script lang="rust">
type State = i32;
fn init() -> State {{ 0 }}
fn add(n: &mut State) {{ *n += 1; }}
</script>
<template><window{attribute}>
<button @click="add()">One</button><button @click="add()">Two</button>
</window></template>"#
            ),
        )
        .unwrap();
        fs::write(dir.join("test.json"),json!([
            {"key":"Tab"},{"assertFocused":"One"},
            {"key":"Tab"},{"assertFocused":"Two"},
            {"key":"Tab"},{"assertFocused":end},
            {"key":"Shift+Tab"},{"assertFocused":if end.is_null() || end=="One" {"Two"} else {"One"}}
        ]).to_string()).unwrap();
        let data = cli(&dir, &["test", "App.rv", "--scenario", "test.json"], true);
        assert_eq!(data["requiresVm"], false);
        if let Some(prev) = host.replace(data["executable"].clone()) {
            assert_eq!(prev, data["executable"]);
            assert_eq!(data["rebuilt"], json!([]));
        }
    }
    fs::write(
        dir.join("App.rv"),
        r#"<template><window tab-boundary="wrap"/></template>"#,
    )
    .unwrap();
    let bad = cli(&dir, &["check", "App.rv"], false);
    assert!(
        bad["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .contains("tab-boundary")
    );
    fs::write(
        dir.join("App.rv"),
        r#"<script lang="rust">
type State = String;
fn init() -> State { String::new() }
</script>
<template><window>
<input v-model="state" aria-label="Content"/>
<input v-model="state" class="outer" aria-label="Border"/>
</window></template>
<style scoped>
input { width: 100px; height: 24px; border: 1px solid black; padding: 4px; }
.outer { box-sizing: border-box; }
</style>"#,
    )
    .unwrap();
    fs::write(
        dir.join("test.json"),
        json!([
            {"assertBounds":{"label":"Content","width":110,"height":34}},
            {"assertBounds":{"label":"Border","width":100,"height":24}}
        ])
        .to_string(),
    )
    .unwrap();
    cli(&dir, &["test", "App.rv", "--scenario", "test.json"], true);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn emit_uses_the_selected_renderer_contract() {
    let old = std::env::temp_dir().join(format!("ruvue-legacy-renderer-{}", std::process::id()));
    fs::create_dir_all(old.join("src")).unwrap();
    fs::write(old.join("src/lib.rs"), "").unwrap();
    fs::write(
        old.join("Cargo.toml"),
        "[package]\nname='ruvis'\nversion='0.2.1'\n",
    )
    .unwrap();
    for json in [false, true] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_ruvue"));
        cmd.current_dir(root())
            .env_remove("RUVIS_PATH")
            .args(["emit", "tools/css-compat/Interaction.rv"]);
        if json {
            cmd.arg("--json");
        }
        let output = cmd.output().unwrap();
        assert!(output.status.success(), "{:?}", output.stderr);
        let source = String::from_utf8(output.stdout).unwrap();
        assert!(source.contains("MotionProperty"));
        assert!(source.contains("DiscreteGradient"));
        let legacy = cmd.env("RUVIS_PATH", &old).output().unwrap();
        assert!(!legacy.status.success());
        let diagnostic = format!(
            "{}{}",
            String::from_utf8_lossy(&legacy.stdout),
            String::from_utf8_lossy(&legacy.stderr)
        );
        assert!(diagnostic.contains("Expected Ruvis 0.2.6"), "{diagnostic}");
    }
    fs::remove_dir_all(old).unwrap();
}
