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
        &["new", dir.to_str().unwrap(), "--backend", "ruvis"],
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
        dir.join("App.ruvue"),
        "<template><Window>\n<Bad/></Window></template>",
    )
    .unwrap();
    assert_eq!(cli(&dir, &["check"], false)["diagnostics"][0]["line"], 2);
    fs::write(dir.join("App.ruvue"), "<template><Window/></template>").unwrap();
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
        ("Instances", 22),
        ("Layout", 9),
    ] {
        let result = cli(
            &examples,
            &[
                "test",
                &format!("{entry}.ruvue"),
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
            "Layout.ruvue",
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
            "Layout.ruvue",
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
        &["tree", "Settings.ruvue", "--backend", "ruvis"],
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
            &[cmd, "Hello.ruvue", "--backend", "ruvis", "--smoke"],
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
                "Numeric.ruvue",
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
                "Nested.ruvue",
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
