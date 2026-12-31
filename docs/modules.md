# Rust modules and public components

[简体中文](modules.zh-CN.md) · [Source packages](source-packages.md) · [Cargo applications](cargo-apps.md)

Use ordinary Rust modules and Cargo visibility for functions and data types. List template components in the package manifest under `package.metadata.ruvue.components`.

## Cross-package example

The [base package](../examples/source-packages/base/Cargo.toml) exposes Caption. The library imports it in [Greeting.rv](../examples/source-packages/kit/src/Greeting.rv). The application imports Greeting through its direct dependency alias `kit` and calls Rust functions to process data. To import Caption directly, the application must also declare a direct dependency on base.

The library build script calls `ruvue_build::export()`. Cargo forwards metadata through a unique `links` name. The application calls `ruvue_build::compile_rust()` and uses `ruvue::app!()` in the binary entry point. See the [application view](../examples/source-packages/reader/src/App.rv).

Run `python tools/cargo-native.py` from the repository root to check source updates, asset renames, private exports and indirect dependencies.
