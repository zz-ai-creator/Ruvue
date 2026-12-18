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
