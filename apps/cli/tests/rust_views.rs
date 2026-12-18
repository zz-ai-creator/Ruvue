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
        fs::write(self.0.join("Counter.ruvue"), source).unwrap();
        invoke(&self.0, &["emit", "Counter.ruvue"], success)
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
fn same_rust_changes_only_the_view_document() {
    let dir = Fixture::new();
    let sample = include_str!("../../../examples/rust-counter/Counter.ruvue");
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
fn invalid_expressions_do_not_fall_back_to_a_vm() {
    let dir = Fixture::new();
    let sample = include_str!("../../../examples/rust-counter/Counter.ruvue");
    for (from, to) in [
        ("{{ state }}", "{{ absent }}"),
        ("{{ state }}", "{{ state = 4 }}"),
        ("{{ doubled }}", "{{ doubled() }}"),
        ("{{ state }}", "{{ state && true }}"),
        ("{{ state }}", "{{ true ? state : false }}"),
        ("@click=\"increment\"", "@click=\"unknown\""),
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
fn native_rejection_includes_the_import_chain() {
    let value = invoke(
        &root(),
        &[
            "check",
            "crates/ruvue-backend-ruvis/tests/fixtures/controlled/Locked.ruvue",
        ],
        false,
    );
    let msg = value["diagnostics"][0]["message"].as_str().unwrap();
    assert!(
        msg.contains("Locked.ruvue -> ") && msg.ends_with("LockedField.ruvue"),
        "{msg}"
    );
}

#[test]
#[ignore = "Builds real Rust behavior hosts"]
fn rust_counter_real_hosts() {
    for (file, scenario) in [
        ("Counter.ruvue", "test.json"),
        ("Struct.ruvue", "test.json"),
        ("Interactive.ruvue", "interactive.json"),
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
