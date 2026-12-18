//! Compile component sources inside Cargo without spawning another build.
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    sync::Arc,
};

pub mod bindings;
pub mod project;
mod registry;
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[doc(hidden)]
pub fn desktop(script: bool, probe: Option<(&str, &str)>) -> String {
    let mut out = String::from(include_str!("ruvis_hardware.inc"));
    if script && let Some((code, _)) = probe {
        out.push_str(code);
    }
    out.push_str(ruvue_backend_ruvis::desktop_host(script));
    out.push_str(probe.map_or(include_str!("ruvis_main.inc"), |(_, main)| main));
    out
}

fn path_text(path: &Path) -> Result<&str> {
    path.to_str()
        .filter(|s| !s.contains(['\r', '\n']))
        .ok_or_else(|| "Expected a single-line UTF-8 Cargo path".into())
}
fn watch(path: &Path) -> Result<()> {
    println!("cargo::rerun-if-changed={}", path_text(path)?);
    Ok(())
}
fn output(name: &str, bytes: &[u8]) -> Result<PathBuf> {
    let path = PathBuf::from(env::var("OUT_DIR")?).join(name);
    if fs::read(&path).as_deref().ok() != Some(bytes) {
        fs::write(&path, bytes)?;
    }
    Ok(path)
}

/// Forward the package and its direct component dependencies to Cargo dependents.
/// Component libraries must declare a unique package.links value.
pub fn export() -> Result<()> {
    registry::export()
}

/// Compile the current application. Invoke from build.rs.
pub fn compile() -> Result<()> {
    let project = registry::application()?;
    let pkg = project.package();
    let cfg = &pkg.config;
    let entry = project::view(
        &pkg.root,
        &pkg.root.join(
            cfg.entry
                .as_ref()
                .ok_or("Missing package.metadata.ruvue.entry")?,
        ),
    )?;
    let program = ruvue_backend_ruvis::compile_project(&entry, false, project.resolver())
        .map_err(|e| e.to_string())?;
    if program.behavior.is_some() {
        return Err("Rust scripts use ruvue prepare and ruvue::prepared!() at crate root instead of a build script".into());
    }
    for file in program.sources.iter().chain(project.inputs().iter()) {
        watch(file)?;
    }
    let script = program.script.is_some();
    let engine = cfg.runtime.engine.as_deref().unwrap_or("quickjs");
    if script && engine == "native" {
        return Err("Scripts require quickjs or v8".into());
    }
    let gles = cfg.renderer.backend.as_deref() == Some("gles");
    let texture = env::var_os("CARGO_FEATURE_TEXTURE_D3D11").is_some();
    println!("cargo::rustc-check-cfg=cfg(feature, values(\"texture-d3d11\",\"texture-tree\"))");
    if cfg.renderer.texture.is_some() && !texture {
        return Err("Enable the texture-d3d11 application feature for renderer.texture".into());
    }
    if texture && (!gles || env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")) {
        return Err("texture-d3d11 requires Windows and renderer.backend = gles".into());
    }
    for (feature, expected) in [("gles", gles), ("v8", script && engine == "v8")] {
        println!("cargo::rustc-check-cfg=cfg(feature, values(\"{feature}\"))");
        let enabled = env::var_os(format!("CARGO_FEATURE_{}", feature.to_uppercase())).is_some();
        if enabled != expected {
            return Err(format!("Cargo feature {feature} must be {expected}. Forward it to ruvue/{feature} and match the application metadata.").into());
        }
    }
    let assets = project.assets()?;
    if assets.iter().any(|a| a.mode == "copy") {
        return Err("Use embedded or external assets in a Cargo application. Copy mode requires CLI staging.".into());
    }
    let mut body = program.rust;
    bindings::install(Some(&project), &program.native, &mut body, false)?;
    let host = desktop(script, None).replace(
        "feature = \"script\"",
        if script { "all()" } else { "any()" },
    );
    body.push_str(&host);
    project.decorate(&mut body, &assets, true)?;
    let imports = registry::imports(pkg);
    let module = format!(
        "{{\n{imports}\n#[allow(dead_code, unused_imports, clippy::all)]\nmod ruvue_ui {{\nuse ::ruvue::*;\n{body}\npub(super) fn run() {{ main() }}\n}}\nruvue_ui::run()\n}}\n"
    );
    output("ruvue.rs", module.as_bytes())?;
    Ok(())
}

/// Generate the Rust module and independent view document before Cargo starts.
pub fn prepare(
    root: &Path,
    entry: &Path,
    program: &ruvue_backend_ruvis::Program,
    renderer: &str,
) -> Result<PathBuf> {
    let module = program
        .behavior
        .as_ref()
        .ok_or("prepare requires <script lang=\"rust\">")?;
    let view = serde_json::to_vec(&program.development_ir("native", renderer, "desktop")?)?;
    if view.len() > 128 << 20 {
        return Err("Rust view exceeds 128 MiB".into());
    }
    let host = program.prepared_host(renderer, &desktop(true, None));
    let body = format!(
        "{}#[allow(dead_code,unused_imports,clippy::all)]\nmod ruvue_ui {{\nuse ::ruvue::*;\n{host}\npub(super) fn run() {{ main() }}\n}}\npub fn run() {{ruvue_ui::run()}}\n",
        module.marker(entry)
    );
    let dest = root.join("target/ruvue");
    fs::create_dir_all(&dest)?;
    for (name, bytes) in [("app.rs", body.as_bytes()), ("app.rvui", &view)] {
        let path = dest.join(name);
        if fs::read(&path).as_deref().ok() != Some(bytes) {
            fs::write(path, bytes)?;
        }
    }
    Ok(dest.join("app.rs"))
}
