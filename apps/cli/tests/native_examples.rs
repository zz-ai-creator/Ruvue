use std::{path::Path, process::Command};

#[test]
#[ignore = "Requires Ruvis"]
fn public_examples() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    for entry in [
        "bindings/Rust",
        "window-title/App",
        "counter/Rust",
        "events/Rust",
        "hello-world/Rust",
        "layouts/Rust",
        "people/Rust",
        "recorder/Recorder",
        "registry/Rust",
        "settings/Settings",
    ] {
        let file = root.join("examples").join(entry).with_extension("rv");
        {
            let result = Command::new(env!("CARGO_BIN_EXE_ruvue"))
                .current_dir(root)
                .arg("test")
                .arg(&file)
                .arg("--scenario")
                .arg(file.with_file_name("smoke.json"))
                .arg("--json")
                .output()
                .unwrap();
            let data: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
            assert!(
                result.status.success() && data["ok"] == true,
                "{entry}: {data}"
            );
            assert_eq!(data["backend"], "ruvis");
            assert_eq!(data["engine"], "native");
            assert!(
                data["steps"]
                    .as_array()
                    .is_some_and(|s| !s.is_empty() && s.iter().all(|v| v["ok"] == true))
            );
        }
    }
}
