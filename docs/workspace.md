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
| [ruvue-compiler](../crates/ruvue-compiler/src/lib.rs) | Templates, source elements, stylesheet resolution, component contracts and UI IR |
| [ruvue-backend-ruvis](../crates/ruvue-backend-ruvis/src/lib.rs) | Capability versions, import graphs, contract checks and static Rust emission |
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
