# CLI workflow

Use `.rv` for new components. Existing `.vue` and `.ruvue` files remain supported. See [Native Rust views, components and live updates](native-views.md) or run `ruvue run examples/rust-tasks/App.rv --watch`.

English · [Chinese (Simplified)](cli.zh-CN.md)

[M20 Behavior API](m20.md) · [M21 Rust scripts and Vue templates](m21.md) · [Architecture review](m21-review.md)

Use `ruvue new desk --git URL` to source the runtime and build library from a single Git repository without local paths. Commit Cargo.lock to pin the revision.

Configure a [Cargo source package](m11.md). Inspect the program with `ruvue ir FILE --json`.

[Interaction and automation protocol](automation.md)

## Ruvis

Check dynamic names, hiding, unmounting, list references and styles with the bindings scenario.

```sh
ruvue test crates/ruvue-backend-ruvis/examples/Bindings.rv --engine quickjs --scenario crates/ruvue-backend-ruvis/examples/bindings.json --json
```

[Ruvue language and components](language.md) · `ruvue capabilities --json` · `ruvue context FILE --json`

Use a Ruvis development checkout with `desktop::run_with_frame`. Set the source directory using `--ruvis-path`, manifest-relative `ruvis-path`, or `RUVIS_PATH`, in descending priority. The fallback is a sibling `Ruvis` checkout. Build the CLI with `cargo build --locked -p ruvue-cli` and put its binary on PATH.

```sh
ruvue new Desk
cd Desk
ruvue check --json
ruvue build --release --json
ruvue run
ruvue preview --width 480 --height 280
ruvue render --output preview.png --scale 2 --json
ruvue tree --json
ruvue test --scenario smoke.json --json
```

Desktop `build` and `run` default to `--renderer software`. On Windows, `ruvue run --renderer gles --release --smoke` requests hardware ANGLE D3D11. Set `RUVUE_ANGLE_DIR` to a trusted directory containing an architecture-matched `libEGL.dll` and `libGLESv2.dll` pair, or place both beside the executable returned by `build --json`. Keep all applicable ANGLE and third-party notices when redistributing. The build field `requestedRenderer` records intent. The GLES application checks each presented frame and exits with an error on software fallback. Use `--renderer software` to rebuild without ANGLE.

Script-free views run natively. Scripts run on a worker using QuickJS by default or V8 via `--engine v8` or `runtime.engine`. Both `run` and `preview` open interactive windows. Add `--smoke` to exit after the first frame. Restart preview after edits.

`tree`, `render` and `test` run headlessly. Set `--motion reduce|no-preference|system` to select a motion preference. For `tree` and `render`, `--advance-ms 750` advances the virtual clock, including script timers, before sampling. The default is zero and the maximum is 3600000 ms. `--theme light` and `--theme dark` inject an appearance and synchronize a dark switch if present. Use `{"clickAt":[150,200]}` to click logical window coordinates. Discover every action and its argument example in scenario.examples from capabilities. Use `{"assertStyle":{"label":"Progress bar","width":96}}` for logical width or `background` for an RGB panel color. A failed step returns a nonzero exit code. Run the Recorder scenario from the repository root.

```sh
ruvue test crates/ruvue-backend-ruvis/examples/Recorder.rv --engine v8 --scenario crates/ruvue-backend-ruvis/examples/recorder.json --json
```

## Projects and diagnostics

Discover Cargo.toml from the entry or working directory and read `[package.metadata.ruvue]`. Standalone App.rv and App.vue files still work. Use `ruvue metadata --json` to inspect dependencies, exports and assets.

Use `ruvue inspect kit::Greeting --json` to inspect an exported component by direct dependency key. The result includes source, version, props, defaults, events, models, slots and exposed members. Omit the qualifier for unique names. Unqualified built-in names always inspect the primitive.
