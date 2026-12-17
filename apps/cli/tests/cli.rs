use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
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
fn defaults_and_explicit_selection_share_one_backend() {
    let dir = fixture("defaults");
    fs::write(
        dir.join("App.vue"),
        "<template><Window><Text>Hello</Text></Window></template>",
    )
    .unwrap();
    let default = cli(&dir, &["ir"], true);
    assert_eq!(default["backend"], "ruvis");
    assert_eq!(default["engine"], "native");
    assert_eq!(
        default["program"],
        cli(&dir, &["ir", "--backend", "ruvis"], true)["program"]
    );
    let code = cli(&dir, &["emit"], true);
    assert!(code["rust"].is_string());
    assert!(
        !code["rust"]
            .as_str()
            .unwrap()
            .to_lowercase()
            .contains("slint")
    );
    for args in [
        ["--backend", "slint"],
        ["--target", "slint"],
        ["--lib", "test"],
    ] {
        cli(&dir, &["check", args[0], args[1]], false);
    }
    for key in [
        r#""backend":"slint""#,
        r#""libraries":{}"#,
        r#""runtime":{"events":{}}"#,
    ] {
        fs::write(
            dir.join("ruvue.json"),
            format!(r#"{{"entry":"App.vue",{key}}}"#),
        )
        .unwrap();
        cli(&dir, &["check"], false);
    }
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn new_application_uses_default_commands() {
    let root = fixture("new");
    cli(&root, &["new", "sample"], true);
    let dir = root.join("sample");
    let data = cli(&dir, &["context"], true);
    assert_eq!(data["backend"], "ruvis");
    assert_eq!(data["engine"], "quickjs");
    let license = fs::read_to_string(dir.join("LICENSE-Ruvue.txt")).unwrap();
    assert_eq!(license, include_str!("../../../LICENSE"));
    assert!(license.starts_with("MIT License"));
    assert!(dir.join("smoke.json").is_file());
    assert!(cli(&dir, &["emit"], true)["javascript"].is_string());
    cli(&root, &["new", "sample"], false);
    fs::remove_dir_all(root).unwrap();
}
