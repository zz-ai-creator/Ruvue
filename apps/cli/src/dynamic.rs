use super::*;
use std::io::Write;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn root() -> Option<&'static Path> {
    // A shared Cargo target can reuse a build script from a sibling checkout.
    // Resolve the source root from this CLI compilation, never from that script.
    option_env!("RUVUE_DEV_WORKSPACE")?;
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .filter(|root| root.join("apps/cli") == Path::new(env!("CARGO_MANIFEST_DIR")))
        .filter(|root| root.join("crates/ruvue/Cargo.toml").is_file())
}

pub fn dependency(name: &str) -> Result<(&'static str, String)> {
    if let Some(root) = root() {
        let path = root.join("crates").join(name);
        return Ok((
            "path",
            path.to_str()
                .ok_or("Expected UTF-8 toolchain path")?
                .replace('\\', "/"),
        ));
    }
    Ok(("version", format!("={VERSION}")))
}

/// Compile the selected parser in its own Cargo process, so a Rust-only CLI
/// never links either JS engine. The cache key includes the adapter release.
fn checker(cache: &cache::Cache, engine: &str) -> Result<PathBuf> {
    if !matches!(engine, "quickjs" | "v8") {
        return Err("Unknown script engine".into());
    }
    let dir = cache.root.join("checkers").join(VERSION).join(engine);
    fs::create_dir_all(&dir)?;
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("write.lock"))?;
    lock.lock()?;
    let path = dir.join("Cargo.toml");
    let manifest = format!(
        r#"[workspace]
[package]
name="ruvue-{engine}-probe"
edition="2024"
version="0.0.0"
publish=false
[[bin]]
name="probe"
path="main.rs"
[dependencies]
ruvue-{engine}="={VERSION}"
"#
    );
    builder::update(&path, &manifest)?;
    let source =
        include_str!("engine_probe.inc").replace("ruvue_engine", &format!("ruvue_{engine}"));
    builder::update(&dir.join("main.rs"), &source)?;
    Ok(path)
}

pub fn check(path: &Path, code: &str, engine: &str) -> Result<()> {
    let cache = cache::Cache::load()?;
    let mut cmd = Command::new("cargo");
    // Same-version workspaces can otherwise reuse each other's local crates.
    // Isolate the parser check, including its ruvue-view dependency.
    let mut target = cache.target(engine);
    if let Some(root) = root() {
        use sha2::{Digest, Sha256};
        let key = Sha256::digest(root.as_os_str().as_encoded_bytes());
        target.push(format!("check-{}", &format!("{key:x}")[..16]));
    }
    cmd.env("CARGO_TARGET_DIR", target)
        .env("CARGO_PROFILE_DEV_DEBUG", "0")
        .env("CARGO_INCREMENTAL", "0")
        .args(["run", "--quiet"]);
    if let Some(root) = root() {
        cmd.args(["--locked", "--manifest-path"])
            .arg(root.join(format!("crates/ruvue-{engine}/Cargo.toml")))
            .args([
                "--bin",
                if engine == "v8" {
                    "ruvue-v8-check"
                } else {
                    "ruvue-js-check"
                },
            ]);
    } else {
        cmd.arg("--manifest-path").arg(checker(&cache, engine)?);
    }
    let mut child = cmd
        .stdin(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;
    // Drain diagnostics while sending the script. A failed build can exit
    // before reading stdin, in which case its stderr explains the broken pipe.
    let mut input = child.stdin.take().unwrap();
    let (out, sent) = std::thread::scope(|scope| {
        let writer = scope.spawn(move || input.write_all(code.as_bytes()));
        (child.wait_with_output(), writer.join().unwrap())
    });
    let out = out?;
    if !out.status.success() {
        return Err(format!(
            "{}: {}",
            path.display(),
            String::from_utf8_lossy(&out.stderr)
        )
        .into());
    }
    sent?;
    Ok(())
}

#[test]
fn development_root_matches_this_checkout() {
    // Cargo starts package tests in the actual package directory.
    let here = std::env::current_dir().unwrap();
    if here.ends_with("apps/cli") && here.join("../../crates/ruvue/Cargo.toml").is_file() {
        let runtime = here
            .join("../../crates/ruvue-runtime")
            .canonicalize()
            .unwrap();
        let (kind, path) = dependency("ruvue-runtime").unwrap();
        assert_eq!(kind, "path");
        assert_eq!(Path::new(&path).canonicalize().unwrap(), runtime);
    } else {
        assert!(root().is_none());
    }
}
