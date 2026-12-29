//! Compile a literal native template to the real dynamic desktop document.
use std::{env, fs, path::PathBuf, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = PathBuf::from(env::args_os().nth(1).ok_or("expected case directory")?);
    // All fixtures are the same package and Rust module, as in the staged Cargo host.
    // Preserve the native loader's module/ABI verification.
    let mut package = ruvue_compiler::PackagePaths::new(folder.canonicalize()?);
    let entry = package.root.join("src/App.rv");
    package.rust_identity = "rv-wall-host@0.1.0".into();
    let resolver = ruvue_compiler::Resolver::packages([(String::new(), package)].into());
    let renderer = ruvue_build::Renderer::resolve(None)?;
    let start = Instant::now();
    let (program, warnings) = ruvue_compiler::css_diagnostics::capture(|| {
        ruvue_backend_ruvis::compile_for_renderer(
            &entry,
            false,
            Some(resolver),
            false,
            false,
            renderer.features,
        )
    });
    let program = program.map_err(|e| e.to_string())?;
    if !warnings.is_empty() {
        return Err(format!(
            "unexpected CSS diagnostics: {} (first: {})",
            warnings.len(),
            warnings.first().unwrap().message
        )
        .into());
    }
    if program.script.is_some() || program.behavior.is_none() {
        return Err("expected a native Rust model".into());
    }
    let lower = start.elapsed().as_micros();
    let binary = program.binary_view("native", "software", "desktop")?;
    let encoded = start.elapsed().as_micros();
    let source = program.cargo_host("native", "software", &ruvue_build::desktop(true, None));
    let host = renderer.features.assemble(&source);
    let ready = start.elapsed().as_micros();
    if !host.contains("let mut scene = scene_for_template(size);") {
        return Err("expected the dynamic template scene constructor".into());
    }
    if binary.len() > 128 << 20 {
        return Err("view exceeds the Ruvue host limit".into());
    }
    fs::write(folder.join("view.rvui"), &binary)?;
    fs::write(folder.join("host.rs"), host.as_bytes())?;
    println!(
        "{} {} {} {} {}",
        program.ui.nodes().len(),
        binary.len(),
        lower,
        encoded - lower,
        ready - encoded
    );
    Ok(())
}
