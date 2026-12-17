//! Compile a Cargo package's Ruvue entry from its Rust build script.
use std::{env, fs, path::PathBuf, process::Command};

/// Run the compiler without recursively building the application.
/// Include OUT_DIR/ruvue.rs and call ruvue_ui::run from the Rust host.
pub fn compile() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").ok_or("Missing package root")?);
    let dest = PathBuf::from(env::var_os("OUT_DIR").ok_or("Missing Cargo output directory")?);
    println!("cargo:rerun-if-env-changed=RUVUE_CLI");
    let cli = PathBuf::from(env::var_os("RUVUE_CLI").unwrap_or_else(|| "ruvue".into()));
    if cli.is_file() {
        println!("cargo:rerun-if-changed={}", cli.display());
    }
    let proc = Command::new(cli)
        .current_dir(root)
        .args(["emit", "--json", "--manifest-path", "Cargo.toml"])
        .output()?;
    if !proc.status.success() {
        return Err(format!(
            "Ruvue compilation failed: {}{}",
            String::from_utf8_lossy(&proc.stdout),
            String::from_utf8_lossy(&proc.stderr)
        )
        .into());
    }
    let data: serde_json::Value = serde_json::from_slice(&proc.stdout)?;
    for path in data["inputs"].as_array().ok_or("Missing input list")? {
        let path = path.as_str().ok_or("Invalid source path")?;
        if path.contains(['\r', '\n']) {
            return Err("Invalid Cargo input path".into());
        }
        println!("cargo:rerun-if-changed={path}");
    }
    if data["assets"]
        .as_array()
        .is_some_and(|items| items.iter().any(|a| a["mode"] == "copy"))
    {
        return Err(
            "Use embed or external for Cargo hosts. CLI builds stage copied assets.".into(),
        );
    }
    let engine = data["engine"].as_str().ok_or("Unknown engine")?;
    for (name, required) in [("script", engine != "native"), ("v8", engine == "v8")] {
        if env::var_os(format!("CARGO_FEATURE_{}", name.to_uppercase())).is_some() != required {
            return Err(format!("Cargo feature {name} must be {required} for {engine}").into());
        }
    }
    let rust = data["rust"].as_str().ok_or("Expected emitted Rust")?;
    let body = rust
        .strip_prefix("#![allow(dead_code, unused_imports)]\n")
        .ok_or("Unsupported Ruvue compiler output")?;
    let module = format!(
        "#[allow(dead_code, unused_imports)]\npub mod ruvue_ui {{\n{body}\npub fn run() {{ main() }}\n}}\n"
    );
    let path = dest.join("ruvue.rs");
    if fs::read_to_string(&path).ok().as_ref() != Some(&module) {
        fs::write(path, module)?;
    }
    Ok(())
}
