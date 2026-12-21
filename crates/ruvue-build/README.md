# ruvue-build

Build scripts for Ruvue components. Use `compile_rust` for an embedded Rust view, `compile` for script applications and `export` for component packages.

Install stable Rust 1.98 or newer and a native linker. On Windows use MSVC with the C++ build tools and Windows SDK. The initial build downloads dependencies. The following commands target version 0.2.0. Before a release use the repository rehearsal or build the matching checkout.

```sh
cargo install ruvue-cli --version "=0.2.0" --locked
ruvue new desk
cd desk
ruvue check --json
ruvue test --json
ruvue run --watch
```

Click Increment and look for 1. Save a CSS color change. The count should survive. Stop the watcher before editing Rust. The CLI is named `ruvue`. The library package `ruvue` by itself does not install commands.

## Use Cargo

Generated Rust projects use `ruvue::prepared!()`. Run `ruvue prepare` before `cargo build` after changes. Keep `target/ruvue/app.rvui` with the source tree for this workflow. For a standalone Cargo binary use the build script workflow below in a separate project. Copy [the counter](https://github.com/zz-ai-creator/Ruvue/blob/main/examples/counter/Rust.rv) to `src/App.rv`.

```toml
# Cargo.toml
[package]
name = "desk"
version = "0.1.0"
edition = "2024"

[package.metadata.ruvue]
entry = "src/App.rv"

[dependencies]
ruvue = "0.2"

[build-dependencies]
ruvue-build = "0.2"
```

```rust,ignore
// build.rs
fn main() {
    ruvue_build::compile_rust().unwrap();
}
```

```rust,ignore
// src/main.rs
ruvue::app!();
```

`cargo run` builds and opens the application. `cargo build --release` embeds the view in the executable. Cargo may rebuild after template or CSS changes in this mode. Use CLI watch for live edits. Distribute required external assets, notices and platform libraries with your app.

## Choose the script engine

The default Rust library has neither JS engine enabled. For TS try `ruvue new notes --lang ts --engine quickjs`. For JS try `ruvue new notes-js --lang js --engine v8`. Both need a native toolchain. V8 can download platform-specific binaries. On Windows keep Cargo home and the V8 target on the same drive. Script-only applications use `ruvue_build::compile()` and `ruvue::run!()`. Mixed Rust entries need the matching engine feature and runtime metadata. See [engine boundaries](https://github.com/zz-ai-creator/Ruvue/blob/main/docs/guide/reload.md).

Ruvis 0.2 resolves from the registry. Use local overrides only for development. An installed CLI caches generated hosts independently of the source project. Run `ruvue cache info --json` to locate them.

[Guides](https://github.com/zz-ai-creator/Ruvue/blob/main/docs/README.md) · MITNC-1.0
