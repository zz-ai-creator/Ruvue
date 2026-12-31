use super::*;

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
