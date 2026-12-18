use std::{path::Path, process::Command};

#[test]
#[ignore = "Requires Ruvis, QuickJS and V8"]
fn public_examples() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    for entry in [
        "bindings/Bindings",
        "native-bridge/App",
        "counter/Counter",
        "events/Events",
        "hello-world/App",
        "layouts/LayoutDemo",
        "people/People",
        "recorder/Recorder",
        "recorder-js/Recorder",
        "registry/RegistryDemo",
        "settings/Settings",
    ] {
        let file = root.join("examples").join(entry).with_extension("ruvue");
        for engine in ["quickjs", "v8"] {
            let result = Command::new(env!("CARGO_BIN_EXE_ruvue"))
                .current_dir(root)
                .arg("test")
                .arg(&file)
                .args(["--engine", engine, "--scenario"])
                .arg(file.with_file_name("smoke.json"))
                .arg("--json")
                .output()
                .unwrap();
            let data: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
            assert!(
                result.status.success() && data["ok"] == true,
                "{entry} {engine}: {data}"
            );
            assert_eq!(data["backend"], "ruvis");
            assert_eq!(data["engine"], engine);
            assert!(
                data["steps"]
                    .as_array()
                    .is_some_and(|s| !s.is_empty() && s.iter().all(|v| v["ok"] == true))
            );
        }
    }
}
