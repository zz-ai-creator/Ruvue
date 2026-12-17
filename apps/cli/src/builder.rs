use super::*;
pub(super) fn update(path: &Path, data: &str) -> std::io::Result<()> {
    if fs::read_to_string(path).as_deref().ok() != Some(data) {
        fs::write(path, data)?;
    }
    Ok(())
}
/// Accompany copied templates without setting a license for the user's application.
pub fn notices(dir: &Path) -> std::io::Result<()> {
    for (name, text) in [
        ("LICENSE-Ruvue.txt", include_str!("../../../LICENSE")),
        (
            "MIT-legacy-Ruvue.txt",
            include_str!("../../../licenses/MIT-legacy.txt"),
        ),
        (
            "ATTRIBUTION-Ruvue.txt",
            include_str!("../../../licenses/ATTRIBUTION.txt"),
        ),
    ] {
        update(&dir.join(name), text)?;
    }
    Ok(())
}

#[cfg(feature = "slint")]
pub fn build(
    opts: &Options,
    generated: &ruvue_backend_slint::Generated,
    js: Option<&str>,
) -> Result<(PathBuf, bool)> {
    let input = &opts.entry;
    let release = opts.release;
    let preview = matches!(opts.command.as_str(), "tree" | "render" | "test");
    let engine = if js.is_some() {
        opts.engine.as_str()
    } else {
        "native"
    };
    let output = &generated.slint;
    let map = generated.source_map();
    let dest = env::var_os("RUVUE_CACHE_DIR")
        .map(PathBuf::from)
        .unwrap_or(env::current_dir()?.join("target").join("ruvue"));
    let stem = input.file_stem().and_then(|s| s.to_str()).ok_or(USAGE)?;
    let output_dir = env::var_os("RUVUE_OUTPUT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| dest.clone());
    let prefix = if preview { "preview" } else { "app" };
    let host = output_dir.join(format!("{prefix}-{stem}"));
    fs::create_dir_all(&dest)?;
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dest.join("build.lock"))?;
    lock.lock()?;
    fs::create_dir_all(&host)?;
    let template = if preview {
        [
            ("Cargo.toml", include_str!("../preview/Cargo.toml.in")),
            ("Cargo.lock", include_str!("../preview/Cargo.lock.in")),
            ("main.rs", include_str!("../preview/main.rs")),
            ("build.rs", include_str!("../preview/build.rs")),
        ]
    } else {
        [
            ("Cargo.toml", include_str!("../host/Cargo.toml.in")),
            ("Cargo.lock", include_str!("../host/Cargo.lock.in")),
            ("main.rs", include_str!("../host/main.rs")),
            ("build.rs", include_str!("../host/build.rs")),
        ]
    };
    notices(&host)?;
    update(&host.join("App.slint.map.json"), &map)?;
    update(&host.join("App.slint"), output)?;
    if let Some(code) = js {
        update(&host.join("Logic.js"), code)?;
    }
    for (name, text) in template {
        let mut body = text.to_string();
        if js.is_some() {
            match name {
                "Cargo.toml" => {
                    if !preview {
                        body = body.replace(
                            "[dependencies]",
                            r#"[dependencies]
serde_json = "=1.0.157"
i-slint-core = { version = "=1.19.1", default-features = false }"#,
                        );
                        body = body.replace(
                            r#""backend-winit""#,
                            r#""backend-winit", "unstable-winit-030""#,
                        );
                    }
                    let base = dynamic::root();
                    body = body.replace(
                        "[dependencies]",
                        &format!(
                            "[dependencies]\nruvue-runtime={{path={}}}\nruvue-{engine}={{path={}}}",
                            json!(base.join("crates/ruvue-runtime")),
                            json!(base.join(format!("crates/ruvue-{engine}")))
                        ),
                    );
                }
                "Cargo.lock" => {
                    body = match (preview, engine) {
                        (true, "v8") => include_str!("../preview/v8.lock.in"),
                        (false, "v8") => include_str!("../host/v8.lock.in"),
                        (true, _) => include_str!("../preview/quickjs.lock.in"),
                        (false, _) => include_str!("../host/quickjs.lock.in"),
                    }
                    .into()
                }
                "main.rs" => {
                    body = body
                        .replace("// @mount", "let mount=dynamic_host::attach(&app)?;")
                        .replace(
                            "// @check",
                            if preview {
                                "mount.check()?; advance(0); mount.check()?;"
                            } else {
                                "mount.check()?;"
                            },
                        );
                    body += &dynamic::bridge(generated, engine, preview, &opts.policies);
                }
                _ => {}
            }
        }
        update(&host.join(name), &body)?
    }
    let cache = if engine == "v8" {
        dynamic::v8_cache()?
    } else {
        dest.join("cargo")
    };
    let mut build = Command::new("cargo");
    build
        .args(["build", "--locked", "--manifest-path"])
        .arg(host.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&cache);
    if release {
        build.arg("--release");
    }
    let result = build
        .arg("--message-format=json-render-diagnostics")
        .output()?;
    if !result.status.success() {
        return Err(format!(
            "Native build failed: {}",
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    let target = if preview {
        "ruvue-preview"
    } else {
        "ruvue-app"
    };
    let message = String::from_utf8_lossy(&result.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|m| m["target"]["name"] == target && m["executable"].is_string())
        .ok_or("Cargo did not report a runnable artifact")?;
    let cached = message["fresh"] == true;
    let artifact = PathBuf::from(message["executable"].as_str().unwrap());
    let binary = host.join(format!("{stem}{}", env::consts::EXE_SUFFIX));
    if (!cached || !binary.exists() || fs::read(&artifact)? != fs::read(&binary)?)
        && let Err(err) = fs::copy(&artifact, &binary)
    {
        // A running Windows executable is locked. Never run a stale build.
        if err.kind() != std::io::ErrorKind::PermissionDenied
            || fs::read(&artifact)? != fs::read(&binary)?
        {
            return Err(format!(
                "Cannot update {}. Close the window if it is running. {err}",
                binary.display()
            )
            .into());
        }
    }
    Ok((binary, cached))
}
