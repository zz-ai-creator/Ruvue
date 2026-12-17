use super::*;
#[cfg(feature = "slint")]
pub use ruvue_backend_slint::bridge;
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
    if engine == "v8" {
        cmd.env("CARGO_TARGET_DIR", v8_cache()?);
    }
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
pub fn v8_cache() -> Result<PathBuf> {
    if let Some(path) = env::var_os("RUVUE_V8_TARGET_DIR") {
        return Ok(path.into());
    }
    // rusty_v8 on Windows needs its build directory on the registry drive.
    if cfg!(windows)
        && env::var_os("CARGO_HOME").is_none()
        && let Some(local) = env::var_os("LOCALAPPDATA")
    {
        return Ok(PathBuf::from(local).join("Ruvue/v8-cargo"));
    }
    if let Some(home) = env::var_os("CARGO_HOME") {
        return Ok(PathBuf::from(home).join("ruvue-v8-target"));
    }
    Ok(root().join("target/ruvue/v8-cargo"))
}
