fn main() {
    // A packaged CLI must never depend on the build machine's registry paths.
    println!("cargo:rerun-if-changed=build.rs");
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    if here.ends_with("apps/cli")
        && let Some(root) = here.ancestors().nth(2)
        && root.join("crates/ruvue-build/Cargo.toml").is_file()
    {
        println!("cargo:rustc-env=RUVUE_DEV_ROOT={}", root.display());
    }
}
