#![doc = include_str!("../README.md")]
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    sync::Arc,
};

fn renderer_manifest() -> Option<PathBuf> {
    let root = PathBuf::from(env::var_os("RUVIS_PATH")?);
    let nested = root.join("crates/ruvis/Cargo.toml");
    Some(if nested.is_file() {
        nested
    } else {
        root.join("Cargo.toml")
    })
}

fn renderer_inputs() {
    println!("cargo:rerun-if-env-changed=RUVIS_PATH");
    if let Some(file) = renderer_manifest() {
        println!("cargo:rerun-if-changed={}", file.display());
    }
}

fn cargo_renderer(source: String) -> Result<String> {
    renderer_host(&source, renderer_manifest().as_deref()).map(|s| s.into_owned())
}

fn renderer_caps(path: &Path) -> Result<toml::Table> {
    let doc = fs::read_to_string(path)?.parse::<toml::Table>()?;
    let package = doc.get("package").ok_or("Missing Ruvis package")?;
    if package.get("version").and_then(|v| v.as_str()) != Some("0.2.3") {
        return Err("Expected Ruvis 0.2.3".into());
    }
    let caps = package
        .get("metadata")
        .and_then(|m| m.get("ruvis"))
        .and_then(|m| m.get("capabilities"))
        .ok_or("Missing Ruvis capabilities")?;
    let supports = |name: &str| {
        caps.get(name)
            .and_then(|v| v.as_integer())
            .is_some_and(|n| n >= 1)
    };
    for cap in [
        "clip-bounds",
        "list-navigation",
        "listener-lifecycle",
        "desktop-events",
        "motion-tracks",
    ] {
        if !supports(cap) {
            return Err(format!("Ruvis 0.2.3 requires {cap} revision 1").into());
        }
    }
    Ok(caps
        .as_table()
        .ok_or("Invalid renderer capabilities")?
        .clone())
}

pub fn renderer_features(manifest: Option<&Path>) -> Result<ruvue_backend_ruvis::RendererFeatures> {
    let Some(path) = manifest else {
        return Ok(Default::default());
    };
    let caps = renderer_caps(path)?;
    Ok(ruvue_backend_ruvis::RendererFeatures {
        pointer_events: caps
            .get("pointer-events")
            .and_then(toml::Value::as_integer)
            .is_some_and(|n| n >= 1),
    })
}

/// Registry 0.2.3 has the baseline APIs. Development builds can additionally
/// expose input-preview hooks at the same package version.
pub fn renderer_host<'a>(
    source: &'a str,
    manifest: Option<&Path>,
) -> Result<std::borrow::Cow<'a, str>> {
    use std::borrow::Cow;
    let Some(path) = manifest else {
        return Ok(Cow::Borrowed(source));
    };
    let caps = renderer_caps(path)?;
    let supports = |name: &str| {
        caps.get(name)
            .and_then(toml::Value::as_integer)
            .is_some_and(|n| n >= 1)
    };
    let mut source = Cow::Borrowed(source);
    if supports("element-blur") {
        source = Cow::Owned(ruvue_backend_ruvis::element_blur_host(&source));
    }
    if supports("pointer-events") {
        source = Cow::Owned(ruvue_backend_ruvis::pointer_events_host(&source));
    }
    if supports("raw-input") {
        source = Cow::Owned(ruvue_backend_ruvis::media_scale_host(&source));
    }
    if supports("slider") && source.contains("// @slider_role") {
        source =
            Cow::Owned(source.replace("// @slider_role", r#"Role::Slider => ("Slider", None),"#));
    }
    if [
        "raw-input",
        "edit-preview",
        "motion-events",
        "activation-preview",
    ]
    .iter()
    .all(|cap| supports(cap))
    {
        let mut host = ruvue_backend_ruvis::standard_input_host(
            &source,
            supports("clipboard-preview"),
            supports("selection-events"),
            supports("node-parent"),
            supports("popup-events"),
            supports("drag-events"),
            (
                supports("drag-effects"),
                supports("drag-empty"),
                supports("drag-source-modifiers"),
            ),
        );
        if supports("layout-boxes") && supports("intersection-geometry") {
            ruvue_backend_ruvis::install_observer_geometry(&mut host);
        }
        return Ok(Cow::Owned(host));
    }
    Ok(source)
}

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
    renderer_inputs();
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
        renderer_features(renderer_manifest().as_deref())?,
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
    let mut body = cargo_renderer(program.rust)?;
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
    output(
        "ruvue.rs",
        host_features::cargo_source(&pkg.root, module)?.as_bytes(),
    )?;
    Ok(())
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
pub fn prepare_library(project: &project::Project) -> Result<PathBuf> {
    let package = project.package();
    check_marker(&package.root, "src/lib.rs")?;
    let mut exports = BTreeMap::new();
    let resolver = project.resolver();
    for (name, file) in &package.exports {
        let mut c = project
            .compile_source(file, &fs::read_to_string(file)?)
            .map_err(|e| format!("{}: {}", file.display(), e.message))?;
        if c.rust.is_none() {
            if !c.setup.code.trim().is_empty() || !c.setup.component_imports.is_empty() {
                continue;
            }
            c.rust = Some(Default::default());
        }
        if !ruvue_compiler::rust::valid_marker(name) {
            return Err(format!("Invalid Rust component name {name}").into());
        }
        ruvue_compiler::rust::load_library(&mut c, file, &resolver)
            .map_err(|e| format!("{}: {}", file.display(), e.message))?;
        exports.insert(name.clone(), c.rust.unwrap());
    }
    if exports.is_empty() {
        return Err("No Rust or static component exports".into());
    }
    let code = ruvue_backend_ruvis::Program::library_source(&exports);
    let dir = package.root.join("ruvue-generated");
    fs::create_dir_all(&dir)?;
    let file = dir.join("views.rs");
    if file.exists() {
        let old = fs::read_to_string(&file)?;
        if old == code {
            return Ok(file);
        }
        if !old.starts_with("// Generated by ruvue prepare.") {
            return Err(format!("Refusing to replace {}", file.display()).into());
        }
    }
    fs::write(&file, code)?;
    Ok(file)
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
    renderer_inputs();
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
        renderer_features(renderer_manifest().as_deref())?,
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
                static_application(&entry, &program, renderer, engine)?,
            )?
            .as_bytes(),
        )?;
        return Ok(());
    }
    let (module, view) = rust_application(&entry, &program, renderer, engine, true)?;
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
    let (body, view) = rust_application(entry, program, renderer, engine, false)?;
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
                    static_application(entry, program, renderer, engine)?,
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
    let source =
        host_features::cargo_source(root, static_application(entry, program, renderer, engine)?)?;
    write_prepared(root, [("app.rs", source.into_bytes())])
}

fn write_prepared<const N: usize>(root: &Path, files: [(&str, Vec<u8>); N]) -> Result<PathBuf> {
    let dest = root.join("target/ruvue");
    fs::create_dir_all(&dest)?;
    for (name, bytes) in files {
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
) -> Result<String> {
    let module = checked_module(program, engine)?;
    let host = cargo_renderer(program.static_cargo_host(engine, renderer, &desktop(true, None)))?;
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
    let mixed = module.declarations().any(|m| m.adapter.is_some());
    match (mixed, engine) {
        (true, "quickjs" | "v8") | (false, "native") => {}
        (true, _) => return Err("Mixed prepared applications require quickjs or v8".into()),
        (false, _) => return Err("Pure Rust prepared applications require native".into()),
    }
    Ok(module)
}
fn rust_application(
    entry: &Path,
    program: &ruvue_backend_ruvis::Program,
    renderer: &str,
    engine: &str,
    embedded: bool,
) -> Result<(String, Vec<u8>)> {
    let module = checked_module(program, engine)?;
    let view = program.binary_view(engine, renderer, "desktop")?;
    if view.len() > 128 << 20 {
        return Err("Rust view exceeds 128 MiB".into());
    }
    let tail = desktop(true, None);
    let host = cargo_renderer(if embedded {
        program.cargo_host(engine, renderer, &tail)
    } else {
        program.prepared_host_with_engine(engine, renderer, &tail)
    })?;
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
