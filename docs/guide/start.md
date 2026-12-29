# Run your first component

[简体中文](start.zh-CN.md) · [Docs](../README.md) · [Installation and Cargo integration](install.md)

## Repository examples

This development checkout uses the bundled Ruvis snapshot in `vendor/ruvis` with external ICU data on Windows. Keep the generated `icudtl.dat` beside the executable. The CLI checks its source fingerprint before generating a host. This snapshot has no published package equivalent.

Start in the repository root. Install stable Rust with Cargo and the native linker for your platform. On Windows use the MSVC toolchain and Visual Studio C++ build tools with a Windows SDK. Allow network access for the initial dependency fetch. Put the built `target/debug` directory on PATH for subsequent commands.

```sh
cargo build --locked -p ruvue-cli
target/debug/ruvue check examples/rust-counter/Counter.rv --json
target/debug/ruvue test examples/rust-counter/Counter.rv --scenario examples/rust-counter/test.json --json
target/debug/ruvue run examples/rust-counter/Counter.rv --watch
```

The test clicks Increment and presses Space. Look for Count 2 and Double 4. The final command opens a desktop window. In another editor change the gap and save. Stop the watcher before changing the Rust action.

## Start a Cargo project

```sh
ruvue new Desk
cd Desk
ruvue check --json
ruvue run --watch
```

`Cargo.toml` owns dependencies and the Ruvue entry. In a workspace use `-p NAME` to disambiguate. When using `ruvue::prepared!()` directly, run `ruvue prepare` again before Cargo after edits. See the [Rust app](../../examples/rust-app) and [CLI](../cli.md).
For an explicit Ruvis path, the CLI checks `--ruvis-path`, manifest-relative `ruvis-path` and `RUVIS_PATH` in descending priority. Use a copy that matches the development snapshot fingerprint.
