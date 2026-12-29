# Cargo-native applications

[简体中文](cargo-apps.zh-CN.md) · [Package configuration](source-packages.md) · [Example workspace](../examples/source-packages/Cargo.toml)

## Rust applications

The default [starter](../apps/cli/src/project.rs) uses `ruvue::prepared!()`. Keep its generated entry point. Run these commands from the repository checkout with the matching CLI on PATH.

```sh
ruvue new desk
cd desk
ruvue prepare
cargo run
```

Repeat `ruvue prepare` after source changes before building directly with Cargo. For interactive edits use `ruvue run --watch`. To generate the application during a Cargo build, follow the [build script example](guide/install.md) in a separate project. It combines `ruvue_build::compile_rust()` with `ruvue::app!()`.

## Desktop rendering

Software rendering is the default. For a Windows application on this development checkout, merge the following settings into `Cargo.toml`. The `ruvue/gpu` feature enables `ruvis/gpu`. Ruvis selects the graphics backend and manages the device and driver interface.

```toml
[package.metadata.ruvue.renderer]
backend = "gpu"

[features]
gpu = ["ruvue/gpu"]
```

If you use `ruvue::prepared!()`, repeat `ruvue prepare` after configuration changes. Run `cargo run --features gpu` to match the renderer setting. To switch back, set `backend` to `"software"` and omit `--features gpu`. For CLI builds and runs, request acceleration with `--renderer gpu`.

## Script applications

The [sample reader](../examples/source-packages/reader/Cargo.toml) enables `ruvue/quickjs` and imports `sample-kit` as `kit`. Its build script calls `ruvue_build::compile()` and its executable calls `ruvue::run!()`. The [runtime crate](../crates/ruvue/Cargo.toml) has no engine enabled by default. Choose the engine explicitly in a hand-written manifest. Run the sample from the repository root.

```sh
cargo run --locked --manifest-path examples/source-packages/Cargo.toml -p sample-reader -- --smoke
```

## Component packages

A library declares a unique `package.links`, for example `ruvue_sample_kit`, and uses [the default index](modules.md) or sets `package.metadata.ruvue.exports`. See [sample-kit](../examples/source-packages/kit/Cargo.toml). Call `ruvue_build::export()` from build.rs and include `ruvue_imports.rs` from OUT_DIR at library scope. No runtime dependency is required for a source-only package. The application owns the runtime.

Cargo passes links metadata to direct dependents. A leaf can emit `cargo::metadata=ruvue_root` and `cargo::metadata=ruvue_version` with its manifest directory and package version. A composite library also forwards the descriptor file through `ruvue_deps`. The compiler resolves imports relative to the declaring package. Only direct normal dependencies under `[dependencies]` are importable. Renamed keys and inherited workspace dependency names are supported. Cargo permits one provider per links value in a dependency graph. Avoid duplicate provider versions and target-specific aliases.

The build reads the resolved provider descriptors and manifests. It never invokes Cargo metadata or an external compiler process. Generated imports reference the Rust dependency names so Cargo can track them. Build scripts write only to OUT_DIR. Asset names use `@assets/file` for the application and `name@version/@assets/file` for dependencies. Embedded bytes participate in Rust dependency tracking. The host manages external files. Use the CLI staging path for copy mode.
