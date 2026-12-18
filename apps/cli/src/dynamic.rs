use super::*;
use std::io::Write;

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_owned()
}
pub fn check(path: &Path, code: &str, engine: &str) -> Result<()> {
    let mut cmd = Command::new("cargo");
    cmd.env("CARGO_TARGET_DIR", cache::Cache::load()?.target(engine))
        .env("CARGO_PROFILE_DEV_DEBUG", "0")
        .env("CARGO_INCREMENTAL", "0");
    let mut child = cmd
        .args(["run", "--quiet", "--locked", "--manifest-path"])
        .arg(root().join(format!("crates/ruvue-{engine}/Cargo.toml")))
        .args([
            "--bin",
            if engine == "v8" {
                "ruvue-v8-check"
            } else {
                "ruvue-js-check"
            },
        ])
        .stdin(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;
    child.stdin.take().unwrap().write_all(code.as_bytes())?;
    let out = child.wait_with_output()?;
    if !out.status.success() {
        return Err(format!(
            "{}: {}",
            path.display(),
            String::from_utf8_lossy(&out.stderr)
        )
        .into());
    }
    Ok(())
}
