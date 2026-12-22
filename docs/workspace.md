# Workspace layout and builds

English · [简体中文](workspace.zh-CN.md)

The [virtual workspace](../Cargo.toml) centralizes package metadata, local dependencies and lints. Cargo resolves workspace members against one lockfile. Keep reusable code under crates and executable applications under apps.

| Package | Ownership |
|---|---|
| [ruvue](../crates/ruvue/src/lib.rs) | Desktop application entry and runtime dependencies |
| [ruvue-build](../crates/ruvue-build/src/lib.rs) | Cargo build scripts, component package resolution and code generation |
| [ruvue-parser](../crates/ruvue-parser/src/lib.rs) | Borrowed component blocks and byte offsets |
| [ruvue-css](../crates/ruvue-css/src/lib.rs) | CSS syntax, values, media queries, keyframes and source offsets |
| [ruvue-view](../crates/ruvue-view/src/lib.rs) | Listener plans, view model and RVUI codec |
| [ruvue-web](../crates/ruvue-web/src/lib.rs) | DOM event definitions, Web values and algorithms independent of the host and VM |
| [ruvue-v8](../crates/ruvue-v8/src/lib.rs) | V8 adapter with its own manifest and lockfile |
| [ruvue-compiler](../crates/ruvue-compiler/src/lib.rs) | Templates, source elements, stylesheet resolution, component contracts and UI IR |
| [ruvue-backend-ruvis](../crates/ruvue-backend-ruvis/src/lib.rs) | Capability versions, import graphs, contract checks and static Rust emission |
| [ruvue-runtime](../crates/ruvue-runtime/src/lib.rs) | Script engine interface, values and session lifecycle |
| [ruvue-quickjs](../crates/ruvue-quickjs/src/lib.rs) | QuickJS adapter and syntax checker |
| [ruvue-cli](../apps/cli/src/main.rs) | The `ruvue` binary, project configuration, generated desktop and preview hosts |

Default builds include the parser, CSS rules, compiler, Ruvis adapter and CLI.

## Verification

Run from the repository root. Use `crates/ruvue-parser` as the local dependency path for `ruvue_parser::parse`.

```sh
cargo metadata --locked --no-deps --format-version 1
cargo build --locked --bin ruvue
cargo run --locked -p ruvue-cli -- check examples/settings/Settings.rv
cargo test --workspace --locked
cargo package --locked -p ruvue-parser
```

```powershell
pwsh -File tools/verify.ps1
```

The [verification script](../tools/verify.ps1) defaults to focused L1. Use `-Level Core` for formatting, Clippy and workspace tests. Add `-Native` for previews and the [scenarios](automation.md) with both QuickJS and V8. Paths are relative to the repository root. See [verification](workspace.md) for individual gates.

The optional [V8 adapter](guide/scripts.md) has its own workspace. Enable it with `--engine v8`.
