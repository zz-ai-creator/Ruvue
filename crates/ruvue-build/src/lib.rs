#![doc = include_str!("../README.md")]
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    sync::Arc,
};

mod export_cache;
mod renderer;
pub use renderer::{RUVIS_GIT, RUVIS_REV, RUVIS_SNAPSHOT, Renderer, STANDARD_INPUT};

pub mod bindings;
pub mod host_features;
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

/// The checked renderer must expose per-frame hardware evidence. A backend
/// feature alone cannot distinguish a software Vulkan adapter from hardware.
pub fn supports_hardware_reporting() -> bool {
    include_str!("registry-ruvis.toml")
        .parse::<toml::Table>()
        .ok()
        .is_some_and(|profile| profile["features"].get("gpu").is_some())
}

pub const GPU_UNVERIFIED: &str = "This Ruvis snapshot lacks the gpu hardware-frame reporting API required by --renderer gpu. Use the software renderer.";

fn check_hardware_request(gpu: bool) -> Result<()> {
    if gpu && !supports_hardware_reporting() {
        return Err(GPU_UNVERIFIED.into());
    }
    Ok(())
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

fn library_source(
    project: &project::Project,
    seen: &mut std::collections::BTreeSet<PathBuf>,
) -> Result<String> {
    let mut exports = BTreeMap::new();
    let resolver = project.resolver();
    for (name, file) in &project.package().exports {
        if !ruvue_compiler::rust::valid_marker(name) {
            return Err(format!("Invalid Rust component name {name}").into());
        }
        exports.insert(name.clone(), project.export_module(file, seen, &resolver)?);
    }
    if exports.is_empty() {
        return Err("No Rust or static component exports".into());
    }
    Ok(ruvue_backend_ruvis::Program::library_source(&exports))
}

/// Compile the current application. Invoke from build.rs.
pub fn compile() -> Result<()> {
    let features = renderer::cargo_inputs()?;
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
    let program = ruvue_backend_ruvis::compile_for_renderer(
        &entry,
        false,
        Some(project.resolver()),
        false,
        false,
        features,
    )
    .map_err(|e| e.to_string())?;
    if program.behavior.is_some() {
        return Err("Rust scripts use ruvue prepare and ruvue::prepared!() at crate root instead of a build script".into());
    }
    host_features::check_program(
        &program,
        &cfg.runtime
            .host_features
            .clone()
            .unwrap_or_else(host_features::defaults),
    )?;
    for file in program.sources.iter().chain(project.inputs().iter()) {
        watch(file)?;
    }
    let script = false;
    let gpu = cfg.renderer.backend.as_deref() == Some("gpu");
    if gpu && env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Err("GPU rendering requires a Windows desktop host".into());
    }
    check_hardware_request(gpu)?;
    {
        let (feature, expected) = ("gpu", gpu);
        println!("cargo::rustc-check-cfg=cfg(feature, values(\"{feature}\"))");
        let enabled = env::var_os(format!("CARGO_FEATURE_{}", feature.to_uppercase())).is_some();
        if enabled != expected {
            return Err(format!("Cargo feature {feature} must be {expected}. Forward it to ruvue/{feature} and match the application metadata.").into());
        }
    }
    let mut body = features.assemble(&program.rust).into_owned();
    let host = desktop(script, None).replace(
        "feature = \"native-view\"",
        if script { "all()" } else { "any()" },
    );
    body.push_str(&host);

    decorate_cargo(&project, &mut body)?;
    let imports = registry::imports(pkg);
    let module = format!(
        "{{\n{imports}\n#[allow(dead_code, unused_imports, clippy::all)]\nmod ruvue_ui {{\nuse ::ruvue::*;\n{body}\npub(super) fn run() {{ main() }}\n}}\nruvue_ui::run()\n}}\n"
    );
    output(
        "ruvue.rs",
        host_features::cargo_source(&pkg.root, module)?.as_bytes(),
    )?;
    Ok(())
}

fn decorate_cargo(project: &project::Project, body: &mut String) -> Result<()> {
    let assets = project.assets()?;
    if assets.iter().any(|a| a.mode == "copy") {
        return Err("Use embedded or external assets in a Cargo application. Copy mode requires CLI staging.".into());
    }
    project.decorate(body, &assets, true)
}

fn check_marker(root: &Path, entry: &str) -> Result<()> {
    let file = root.join(entry);
    if file.is_file() && ruvue_compiler::rust::has_views_module(&fs::read_to_string(&file)?) {
        return Err(format!(
            "{}: crate root module views conflicts with generated Rust components",
            file.display()
        )
        .into());
    }
    Ok(())
}

/// Prepare a component library at its declaration site. Include this file in lib.rs.
pub fn prepare_library(project: &project::Project) -> Result<(PathBuf, usize, Value)> {
    let package = project.package();
    check_marker(&package.root, "src/lib.rs")?;
    let (code, reused, index) = export_cache::generate(project)?;
    let dir = package.root.join("ruvue-generated");
    fs::create_dir_all(&dir)?;
    let file = dir.join("views.rs");
    if file.exists() {
        let old = fs::read_to_string(&file)?;
        if old == code {
            return Ok((file, reused, index));
        }
        if !old.starts_with("// Generated by ruvue prepare.") {
            return Err(format!("Refusing to replace {}", file.display()).into());
        }
    }
    fs::write(&file, code)?;
    Ok((file, reused, index))
}

/// Build a Rust component declared by `package.metadata.ruvue.entry`.
/// Invoke in build.rs and use `ruvue::app!()` at the binary crate root.
/// This embeds the view for distribution. For live edits use `ruvue run --watch`.
pub fn compile_rust() -> Result<()> {
    compile_entry(None)
}

/// Compile an additional static Rust view into an independent OUT_DIR module.
/// Call from build.rs for release builds, e.g. compile_rust_entry("src/Picker.rv", "picker.rs").
/// Include the resulting file in the secondary binary. No app.rvui is generated.
pub fn compile_rust_entry(entry: &str, module: &str) -> Result<()> {
    if env::var("PROFILE").as_deref() != Ok("release") {
        return Err("compile_rust_entry requires a release build".into());
    }
    if !valid_module(module) || Path::new(entry).is_absolute() {
        return Err("Expected a package-relative view and a distinct .rs filename".into());
    }
    let dest = PathBuf::from(env::var("OUT_DIR")?).join(module);
    if let Ok(meta) = dest.symlink_metadata()
        && !meta.is_file()
    {
        return Err("Expected a regular output file".into());
    }
    compile_entry(Some((entry, module)))
}

fn valid_module(name: &str) -> bool {
    !name.eq_ignore_ascii_case("app.rs")
        && name.strip_suffix(".rs").is_some_and(|stem| {
            !stem.is_empty()
                && stem
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        })
}

fn compile_entry(extra: Option<(&str, &str)>) -> Result<()> {
    let features = renderer::cargo_inputs()?;
    let project = registry::application()?;
    let pkg = project.package();
    let cfg = &pkg.config;
    let (file, module) = match extra {
        Some(pair) => pair,
        None => {
            check_marker(&pkg.root, "src/main.rs")?;
            (
                cfg.entry
                    .as_deref()
                    .ok_or("Missing package.metadata.ruvue.entry")?,
                "app.rs",
            )
        }
    };
    let entry = project::view(&pkg.root, &pkg.root.join(file))?;
    let program = ruvue_backend_ruvis::compile_for_renderer(
        &entry,
        false,
        Some(project.resolver()),
        false,
        false,
        features,
    )
    .map_err(|e| e.to_string())?;
    host_features::check_program(
        &program,
        &cfg.runtime
            .host_features
            .clone()
            .unwrap_or_else(host_features::defaults),
    )?;
    for file in program.sources.iter().chain(project.inputs().iter()) {
        watch(file)?;
    }
    let engine = cfg.runtime.engine.as_deref().unwrap_or("native");
    let renderer = cfg.renderer.backend.as_deref().unwrap_or("software");
    if renderer == "gpu" && env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Err("GPU rendering requires a Windows desktop host".into());
    }
    println!("cargo:rerun-if-env-changed=RUVUE_DYNAMIC_VIEW");
    if extra.is_some()
        || env::var("PROFILE").as_deref() == Ok("release")
            && env::var_os("CARGO_FEATURE_DYNAMIC_VIEW").is_none()
            && env::var("RUVUE_DYNAMIC_VIEW").as_deref() != Ok("1")
    {
        output(
            module,
            host_features::cargo_source(
                &pkg.root,
                static_application(&entry, &program, renderer, engine, Some(&project))?,
            )?
            .as_bytes(),
        )?;
        return Ok(());
    }
    let (module, view) = rust_application(&entry, &program, renderer, engine, Some(&project))?;
    output("app.rvui", &view)?;
    output(
        "app.rs",
        host_features::cargo_source(&pkg.root, module)?.as_bytes(),
    )?;
    Ok(())
}

/// Generate the Rust module and independent view document before Cargo starts.
pub fn prepare(
    root: &Path,
    entry: &Path,
    program: &ruvue_backend_ruvis::Program,
    renderer: &str,
) -> Result<PathBuf> {
    prepare_with_engine(root, entry, program, renderer, "native")
}

/// Generate a prepared host for the selected application engine. The consumer
/// enables the matching feature on its ruvue dependency, not on its own crate.
pub fn prepare_with_engine(
    root: &Path,
    entry: &Path,
    program: &ruvue_backend_ruvis::Program,
    renderer: &str,
    engine: &str,
) -> Result<PathBuf> {
    check_marker(root, "src/main.rs")?;
    let (body, view) = rust_application(entry, program, renderer, engine, None)?;
    // Older manifests may not declare the feature. Avoid unexpected_cfgs in their crates.
    let manifest: toml::Value = toml::from_str(&fs::read_to_string(root.join("Cargo.toml"))?)?;
    let dynamic = if manifest
        .get("features")
        .and_then(|v| v.get("dynamic-view"))
        .is_some()
    {
        r#"any(debug_assertions,feature="dynamic-view")"#
    } else {
        "debug_assertions"
    };
    let selector = format!(
        "#[cfg({dynamic})]\ninclude!(\"dynamic.rs\");\n#[cfg(not({dynamic}))]\ninclude!(\"static.rs\");\n"
    );
    write_prepared(
        root,
        [
            ("app.rvui", view),
            (
                "static.rs",
                host_features::cargo_source(
                    root,
                    static_application(entry, program, renderer, engine, None)?,
                )?
                .into_bytes(),
            ),
            (
                "dynamic.rs",
                host_features::cargo_source(root, body)?.into_bytes(),
            ),
            ("app.rs", selector.into_bytes()),
        ],
    )
}

/// Prepare only the standalone Rust source for a release-only build directory.
pub fn prepare_release(
    root: &Path,
    entry: &Path,
    program: &ruvue_backend_ruvis::Program,
    renderer: &str,
    engine: &str,
) -> Result<PathBuf> {
    check_marker(root, "src/main.rs")?;
    let source = host_features::cargo_source(
        root,
        static_application(entry, program, renderer, engine, None)?,
    )?;
    write_prepared(root, [("app.rs", source.into_bytes())])
}

fn write_prepared<const N: usize>(root: &Path, files: [(&str, Vec<u8>); N]) -> Result<PathBuf> {
    let dest = root.join("target/ruvue");
    fs::create_dir_all(&dest)?;
    let notice = (
        "LICENSE-Chromium.txt",
        ruvue_backend_ruvis::IMAGE_NOTICE.as_bytes().to_vec(),
    );
    for (name, bytes) in files.into_iter().chain([notice]) {
        let bytes = bytes.as_slice();
        let path = dest.join(name);
        if fs::read(&path).as_deref().ok() != Some(bytes) {
            fs::write(path, bytes)?;
        }
    }
    Ok(dest.join("app.rs"))
}

fn static_application(
    entry: &Path,
    program: &ruvue_backend_ruvis::Program,
    renderer: &str,
    engine: &str,
    cargo: Option<&project::Project>,
) -> Result<String> {
    check_hardware_request(renderer == "gpu")?;
    let module = checked_module(program, engine)?;
    let source = program.static_cargo_host(renderer, &desktop(true, None));
    let mut host = program.ui.features.assemble(&source);
    if let Some(project) = cargo {
        decorate_cargo(project, host.to_mut())?;
    }
    Ok(application_module(&module.marker(entry), &host))
}

fn checked_module<'a>(
    program: &'a ruvue_backend_ruvis::Program,
    engine: &str,
) -> Result<&'a ruvue_compiler::rust::Module> {
    let module = program
        .behavior
        .as_ref()
        .ok_or("prepare requires <script lang=\"rust\">")?;
    if engine != "native" {
        return Err("Expected native engine".into());
    }
    Ok(module)
}
fn rust_application(
    entry: &Path,
    program: &ruvue_backend_ruvis::Program,
    renderer: &str,
    engine: &str,
    cargo: Option<&project::Project>,
) -> Result<(String, Vec<u8>)> {
    check_hardware_request(renderer == "gpu")?;
    let module = checked_module(program, engine)?;
    let view = program.binary_view(renderer, "desktop")?;
    if view.len() > 128 << 20 {
        return Err("Rust view exceeds 128 MiB".into());
    }
    let tail = desktop(true, None);
    let source = if cargo.is_some() {
        program.cargo_host(renderer, &tail)
    } else {
        program.prepared_host(renderer, &tail)
    };
    let mut host = program.ui.features.assemble(&source);
    if let Some(project) = cargo {
        decorate_cargo(project, host.to_mut())?;
    }
    Ok((application_module(&module.marker(entry), &host), view))
}
fn application_module(marker: &str, host: &str) -> String {
    format!(
        "{}#[allow(dead_code,unused_imports,clippy::all)]\nmod ruvue_ui {{\nuse ::ruvue::*;\n{host}\npub(super) fn run() {{ main() }}\n}}\npub fn run() {{ruvue_ui::run()}}\n",
        marker
    )
}

#[test]
fn secondary_module_stays_in_out_dir() {
    assert!(valid_module("picker.rs"));
    for bad in [
        "app.rs",
        "App.rs",
        "../picker.rs",
        "a/b.rs",
        "x:bad.rs",
        "picker.rv",
        ".rs",
    ] {
        assert!(!valid_module(bad));
    }
}
