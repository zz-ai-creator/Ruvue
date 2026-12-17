# Workspace layout and builds

English · [简体中文](workspace.zh-CN.md)

The [virtual workspace](../Cargo.toml) centralizes package metadata, local dependencies and lints. Cargo resolves workspace members against one lockfile. Keep reusable code under crates and executable applications under apps.

| Package | Ownership |
|---|---|
| [ruvue-parser](../crates/ruvue-parser/src/lib.rs) | Borrowed component blocks and byte offsets |
| [ruvue-compiler](../crates/ruvue-compiler/src/lib.rs) | Toolkit-independent template, CSS, component contracts and UI IR |
| [ruvue-backend-slint](../crates/ruvue-backend-slint/src/lib.rs) | Native lowering, registry, diagnostics and source maps |
| [ruvue-backend-ruvis](../crates/ruvue-backend-ruvis/src/lib.rs) | Capability versions, import graphs, contract checks and static Rust emission |
| [ruvue-runtime](../crates/ruvue-runtime/src/lib.rs) | Script engine interface, values and session lifecycle |
| [ruvue-quickjs](../crates/ruvue-quickjs/src/lib.rs) | QuickJS adapter and syntax checker |
| [ruvue-cli](../apps/cli/src/main.rs) | The `ruvue` binary, project configuration, generated desktop and preview hosts |

Default builds include the parser, compiler and CLI. The CLI reads host templates from its package and selects optional script dependencies at build time. Keep the checkout available to the CLI for scripted projects. Generated hosts, the [native probe](../crates/ruvue-backend-slint/tests/native-p1/Cargo.toml) have independent manifests and lockfiles.

## Verification

Run from the repository root. Use `crates/ruvue-parser` as the local dependency path for `ruvue_parser::parse`.

```sh
cargo metadata --locked --no-deps --format-version 1
cargo build --locked --bin ruvue
cargo run --locked -p ruvue-cli -- check examples/settings/Settings.ruvue
cargo test --workspace --locked
cargo package --locked -p ruvue-parser
```

```powershell
pwsh -File tools/verify.ps1
```

The [verification script](../tools/verify.ps1) runs formatting, Clippy and workspace tests. Add `-Native` for previews, desktop builds and the [M7 scenarios](m7.md) with both QuickJS and V8. Paths are relative to the repository root. See [verification](workspace.md) for individual gates.

The optional [V8 adapter](m4.md#optional-v8-adapter) has its own workspace. Enable it with `--engine v8`.
