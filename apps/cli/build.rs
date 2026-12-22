fn main() {
    // A packaged CLI must never depend on the build machine's registry paths.
    println!("cargo:rerun-if-changed=build.rs");
    // Deep component and slot expansion can exceed the Windows main thread's
    // default reserve in debug builds. Reserve address space for the CLI only.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        println!("cargo:rustc-link-arg-bin=ruvue=/STACK:16777216");
    }
    let here = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    if here.ends_with("apps/cli")
        && let Some(root) = here.ancestors().nth(2)
        && root.join("crates/ruvue-build/Cargo.toml").is_file()
    {
        println!("cargo:rustc-env=RUVUE_DEV_WORKSPACE=1");
    }
}
