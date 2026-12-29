# CLI workflow

Run `ruvue api --json` to list mounted APIs or `ruvue api querySelector --json` to inspect the Rust and JS/TS bindings, limitations and errors. No project is required. Known unavailable browser methods return `unsupported`. Unknown names produce a diagnostic.

Use `.rv` for new components. Existing `.vue` and `.ruvue` files remain supported. See [Native Rust views, components and live updates](native-views.md) or run `ruvue run examples/rust-tasks/App.rv --watch`.

English · [Chinese (Simplified)](cli.zh-CN.md)

[Event interfaces](reference/events.md) · [Rust views](native-views.md) · [Host API](guide/script-host.md)

`ruvue new desk` creates a Rust counter without a script engine. Use `ruvue new desk --lang ts` or `--lang js` for QuickJS, adding `--engine v8` to select V8. Use `--git URL` to source the Ruvue dependencies from Git. Commit Cargo.lock to pin the revision. For direct Cargo builds of the Rust starter, run `ruvue prepare` before `cargo run` and after source edits. Existing projects keep their script language.

Configure a [Cargo source package](source-packages.md). Inspect the program with `ruvue ir FILE --json`.

[Interaction and automation protocol](automation.md)

For an optional second opinion on CSS, run `ruvue check FILE --fast --css-reference --json` with the [standalone Stylo tool](../tools/css-reference/README.md). The command checks plain stylesheets, including scoped blocks before rewriting. The tool is built separately. Regular builds and checks do not need it.

## Ruvis

Check dynamic names, hiding, unmounting, list references and styles with the bindings scenario.

```sh
ruvue test crates/ruvue-backend-ruvis/examples/Bindings.rv --engine quickjs --scenario crates/ruvue-backend-ruvis/examples/bindings.json --json
```

[Ruvue language and components](language.md) · `ruvue capabilities --json` · `ruvue context FILE --json`

The default host resolves Ruvis 0.2 from crates.io. For local development use `--ruvis-path`, manifest-relative `ruvis-path` or `RUVIS_PATH` in descending priority. Invalid overrides fail. Neighboring repositories do not participate in resolution. A first run may need network access. Build from source using `cargo build --locked -p ruvue-cli`.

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

Rust and script-free views run natively. JS and TS run on a worker. Both `run` and `preview` open interactive windows. Add `--smoke` to exit after the first frame. Use `ruvue run --watch` for live Rust view and CSS edits.

`tree`, `render` and `test` run headlessly. Set `--motion reduce|no-preference|system` to select a motion preference. For `tree` and `render`, `--advance-ms 750` advances the virtual clock, including script timers, before sampling. The default is zero and the maximum is 3600000 ms. `--theme light` and `--theme dark` inject an appearance and synchronize a dark switch if present. Use `{"clickAt":[150,200]}` to click logical window coordinates. Discover every action and its argument example in scenario.examples from capabilities. Use `{"assertStyle":{"label":"Progress bar","width":96}}` for logical width or `background` for an RGB panel color. A failed step returns a nonzero exit code. Run the Recorder scenario from the repository root.

```sh
ruvue test crates/ruvue-backend-ruvis/examples/Recorder.rv --engine v8 --scenario crates/ruvue-backend-ruvis/examples/recorder.json --json
```

## Projects and diagnostics

Discover Cargo.toml from the entry or working directory and read `[package.metadata.ruvue]`. Standalone App.rv and App.vue files still work. Use `ruvue metadata --json` to inspect dependencies, exports and assets.

Use `ruvue inspect kit::Greeting --json` to inspect an exported component by direct dependency key. The result includes source, version, props, defaults, events, models, slots and exposed members. Omit the qualifier for unique names. Unqualified built-in names always inspect the primitive.
