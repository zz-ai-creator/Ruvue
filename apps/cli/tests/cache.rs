use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "ruvue-cache-test-{}-{}-{:?}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            std::thread::current().id()
        ));
        fs::create_dir_all(&p).unwrap();
        let f = Self(p);
        f.config("150B", "7d");
        f
    }
    fn config(&self, size: &str, age: &str) {
        fs::write(
            self.0.join("config.toml"),
            format!(
                "[cache]\ndirectory='pool'\nmax-size='{size}'\nmax-age='{age}'\nauto-prune=true\n"
            ),
        )
        .unwrap();
    }
    fn invoke(&self, args: &[&str], success: bool) -> Value {
        let out = Command::new(env!("CARGO_BIN_EXE_ruvue"))
            .current_dir(&self.0)
            .env("RUVUE_DEV_HOST", "off")
            .env_remove("RUVUE_CACHE_DIR")
            .env_remove("RUVUE_OUTPUT_DIR")
            .env("RUVUE_CONFIG", self.0.join("config.toml"))
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(out.status.success(), success, "{args:?} {v}");
        v
    }
    fn host(&self, id: &str, at: u64) -> PathBuf {
        let h = self.0.join("pool/hosts").join(id);
        fs::create_dir_all(&h).unwrap();
        fs::write(h.join("build.lock"), "").unwrap();
        fs::write(
            h.join("Cargo.toml"),
            format!("[workspace]\n[package]\nname=\"ruvue-{id}\"\n"),
        )
        .unwrap();
        fs::write(
            h.join(".ruvue-host-v1.json"),
            json!({"id":id,"engine":"native","release":false,"bytes":100,"lastUsed":at})
                .to_string(),
        )
        .unwrap();
        h
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
const A: &str = "0123456789abcdef0123456789abcdef";
const B: &str = "1123456789abcdef0123456789abcdef";
#[test]
fn budget_age_dry_run_and_busy_cache() {
    let f = Fixture::new();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let a = f.host(A, now - 5);
    let b = f.host(B, now);
    let info = f.invoke(&["cache", "info"], true);
    assert_eq!(info["managedBytes"], 200);
    assert_eq!(info["maxBytes"], 150);
    assert_eq!(
        f.invoke(&["cache", "prune", "--dry-run"], true)["selected"],
        json!([A])
    );
    assert!(a.exists());
    let lock = fs::File::open(f.0.join("pool/.ruvue-cache.lock")).unwrap();
    lock.lock_shared().unwrap();
    f.invoke(&["cache", "clean"], false);
    lock.unlock().unwrap();
    drop(lock);
    let guard = fs::File::open(a.join("build.lock")).unwrap();
    guard.lock_shared().unwrap();
    assert_eq!(
        f.invoke(&["cache", "clean", "--dry-run"], true)["skipped"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    guard.unlock().unwrap();
    drop(guard);
    f.invoke(&["cache", "prune"], true);
    assert!(!a.exists() && b.exists());
    f.config("10GiB", "0s");
    f.invoke(&["cache", "prune"], true);
    assert!(!b.exists());
    f.config("overflow", "7d");
    f.invoke(&["cache", "info"], false);
}
#[test]
fn preserve_unrecognized_files_and_independent_cargo_artifacts() {
    let f = Fixture::new();
    let a = f.host(A, 0);
    let b = f.host(B, 0);
    fs::write(a.join("notes.txt"), "keep").unwrap();
    let target = f.0.join("pool/ruvis/cargo/debug");
    fs::create_dir_all(&target).unwrap();
    let exe = target.join(format!("ruvue-{B}{}", std::env::consts::EXE_SUFFIX));
    fs::write(&exe, "").unwrap();
    let shared = target.join("shared.rlib");
    fs::write(&shared, "keep").unwrap();
    let result = f.invoke(&["cache", "clean"], true);
    assert_eq!(result["selected"], json!([B]));
    assert!(a.exists() && !b.exists() && shared.exists() && !exe.exists());
}
#[test]
fn legacy_requires_matching_dep_info() {
    let f = Fixture::new();
    let target = f.0.join("pool/v8-cargo/debug");
    fs::create_dir_all(&target).unwrap();
    for id in [&A[..16], &B[..16]] {
        let name = format!("ruvue-{id}");
        let suffix = std::env::consts::EXE_SUFFIX;
        fs::write(target.join(format!("{name}{suffix}")), "binary").unwrap();
        fs::write(
            target.join(format!("{name}.d")),
            format!(
                "/debug/{name}{suffix}: /ruvis-preview-Test-v8-{}/main.rs",
                &A[..16]
            ),
        )
        .unwrap();
    }
    let fresh = f.invoke(&["cache", "prune", "--legacy", "--dry-run"], true);
    assert!(fresh["selected"].as_array().unwrap().is_empty());
    for id in [&A[..16], &B[..16]] {
        fs::OpenOptions::new()
            .write(true)
            .open(target.join(format!("ruvue-{id}.d")))
            .unwrap()
            .set_modified(SystemTime::now() - std::time::Duration::from_secs(3600))
            .unwrap();
    }
    for dry in [true, false] {
        let mut args = vec!["cache", "prune", "--legacy"];
        if dry {
            args.push("--dry-run");
        }
        let v = f.invoke(&args, true);
        assert_eq!(v["selected"].as_array().unwrap().len(), 1);
        assert_eq!(v["skipped"].as_array().unwrap().len(), 1);
        assert_eq!(target.join(format!("ruvue-{}.d", &A[..16])).exists(), dry);
        assert!(target.join(format!("ruvue-{}.d", &B[..16])).exists());
    }
}
#[test]
#[ignore = "Compiles real Ruvis hosts"]
fn shared_host_and_invalidation() {
    let f = Fixture::new();
    f.config("1GiB", "7d");
    let build = |file: &Path| f.invoke(&["tree", file.to_str().unwrap()], true);
    let a = f.0.join("one/App.ruvue");
    let b = f.0.join("two/App.ruvue");
    let source =
        r#"<template><window width="160px" height="80px"><text>Alpha</text></window></template>"#;
    for file in [&a, &b] {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, source).unwrap();
    }
    let first = build(&a);
    let repeat = build(&b);
    assert_eq!(first["executable"], repeat["executable"]);
    assert_eq!(repeat["cached"], true);
    fs::write(&b, source.replace("Alpha", "Beta")).unwrap();
    let changed = build(&b);
    assert_ne!(first["executable"], changed["executable"]);
    assert_eq!(changed["cached"], false);
    f.config("1B", "7d");
    assert_eq!(build(&b)["cached"], true);
    assert!(!Path::new(first["executable"].as_str().unwrap()).exists());
    assert_eq!(f.invoke(&["cache", "list"], true)["count"], 1);
}
