# CLI workflow

Run `ruvue api --json` to list mounted APIs or `ruvue api querySelector --json` to inspect the Rust and JS/TS bindings, limitations and errors. No project is required. Known unavailable browser methods return `unsupported`. Unknown names produce a diagnostic.

Use `.rv` for new components. Existing `.vue` and `.ruvue` files remain supported. See [Native Rust views, components and live updates](native-views.md) or run `ruvue run examples/rust-tasks/App.rv --watch`.

English · [Chinese (Simplified)](cli.zh-CN.md)

[Event interfaces](reference/events.md) · [Rust views](native-views.md) · [Host API](guide/script-host.md)

`ruvue new desk` creates a Rust counter without a script engine. Use `ruvue new desk --lang ts` or `--lang js` for QuickJS, adding `--engine v8` to select V8. Use `--git URL` to source the Ruvue dependencies from Git. Commit Cargo.lock to pin the revision. For direct Cargo builds of the Rust starter, run `ruvue prepare` before `cargo run` and after source edits. Existing projects keep their script language.

Use `ruvue inspect project --json` to compare the application’s direct Cargo crate names with those forwarded to native Rust previews under `rustHosts`. The preview exposes the selected runtime through the project’s Ruvue crate name, including aliases. A view can use `ruvue::ruvue_runtime::tasks::WebSource` without adding another runtime dependency. Offline rendering does not provide desktop window APIs. Compare `application.rendererManifests` with `preview.rendererManifest` to see which Ruvis sources each host uses. If snapshot validation fails, `preview.rendererError` explains why. Rendering still requires a validated snapshot.

For Rust listeners, read `api.rustAbi.handlerArguments` in argument order. A forwarded click takes a `PointerEvent`, even when `api.emits` shows the string transport slot. A record argument lists its named `fields` in ABI order. `inspect` also lists `styleSources` for custom properties, variable uses, box dimensions, flex sizing, spacing and overflow. Source paths, byte offsets and selector keys describe declarations. Active media, state and inheritance determine the final style. A null `default` means no static default was declared. Rust code can still supply a runtime default.

On a successful offline scenario the raw host returns `ok: true`, empty `diagnostics`, `steps`, `events` and `version`. The CLI adds build diagnostics and `executableDirectory`, which is the base for executable-relative resources. Check the process exit status as well as the scenario result.

Configure a [Cargo source package](source-packages.md). Inspect the program with `ruvue ir FILE --json`.

[Interaction and automation protocol](automation.md)

For an optional second opinion on CSS, run `ruvue check FILE --fast --css-reference --json` with the [standalone Stylo tool](../tools/css-reference/README.md). The command checks plain stylesheets, including scoped blocks before rewriting. The tool is built separately. Regular builds and checks do not need it.

### Resident compiler diagnostics

`ruvue check App.rv --emit-rust --json` performs a full check and includes the desktop Rust source in `rust` on success. It uses the checked program and the normal emit generator. Use it with one application. It cannot be combined with --fast, --ui, --mount, --scenario, --workspace or --strict.

`ruvue context --batch --json` and `ruvue check --fast --batch --json` read UTF-8 JSON lines on stdin. The former returns context diagnostics. The latter checks contracts and includes CSS warnings. Each request uses normal project discovery and compilation. These commands do not build applications or run full Cargo type checking.

```json
{"id":0,"entry":"src/App.rv"}
{"id":1,"entry":"src/Other.rv"}
```

Send consecutive IDs starting at zero. Each response contains `schemaVersion`, `id`, `ok` and `diagnostics`. You may rewrite the same file after receiving its response. Close stdin, require a final `{"schemaVersion":1,"completed":2}` for these two entries and check for exit code zero before accepting results. Compilation errors set `ok:false` per entry and allow the next request. Protocol errors and failed renderer verification invalidate the batch. Keep dependencies fixed during a batch. Standalone files share a renderer profile. Cargo packages resolve their own profiles.

`ruvue check --emit-rust --batch --json` accepts the same requests and requires the same final receipt and exit status. Use trusted inputs. Full checking can invoke Cargo. Read stdout in binary mode. Each entry starts with one UTF-8 JSON line containing `schemaVersion`, `id`, `check`, `rustBytes` and `rustSha256`. The nested `check` is the complete check result without source. Then read exactly `rustBytes` bytes before reading the next line. A new body contains the ordinary UTF-8 `emit` output including its final LF. Verify its SHA-256 against the lowercase hex digest. For `check.ok: true` and zero bytes, retrieve an earlier body from this batch by digest and verify it again. For `check.ok: false` the byte count is zero and the digest is null.

Each entry runs full compilation and generation independently. Standalone files share a bounded index of digests for identical generated input under the fixed renderer. Packages always send their own source. To attribute stderr by entry, drain it concurrently or redirect it to a file and read through the end after each response before sending the next request.

## Ruvis

Check dynamic names, hiding, unmounting, list references and styles with the bindings scenario.

```sh
ruvue test crates/ruvue-backend-ruvis/examples/Bindings.rv --engine quickjs --scenario crates/ruvue-backend-ruvis/examples/bindings.json --json
```

[Ruvue language and components](language.md) · `ruvue capabilities --json` · `ruvue context FILE --json`

This development checkout uses the bundled Ruvis snapshot in `vendor/ruvis` with external ICU data on Windows. Keep the generated `icudtl.dat` beside the executable. The CLI checks its source fingerprint before generating a host. This snapshot has no published package equivalent. For an explicit Ruvis path, the CLI checks `--ruvis-path`, manifest-relative `ruvis-path` and `RUVIS_PATH` in descending priority. Use a copy that matches the development snapshot fingerprint. A first run may need network access. Build from source using `cargo build --locked -p ruvue-cli`.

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

This snapshot exposes `skia-gpu` but lacks per-frame hardware evidence. Use the default `software` renderer. Strict GPU requests return an error.

Rust and script-free views run natively. JS and TS run on a worker. Both `run` and `preview` open interactive windows. Add `--smoke` to exit after the first frame. Use `ruvue run --watch` for live Rust view and CSS edits.

`tree`, `render` and `test` run headlessly. Set `--motion reduce|no-preference|system` to select a motion preference. For `tree` and `render`, `--advance-ms 750` advances the virtual clock, including script timers, before sampling. The default is zero and the maximum is 3600000 ms. `--theme light` and `--theme dark` inject an appearance and synchronize a dark switch if present. Use `{"clickAt":[150,200]}` to click logical window coordinates. Discover every action and its argument example in scenario.examples from capabilities. Use `{"assertStyle":{"label":"Progress bar","width":96}}` for logical width or `background` for an RGB panel color. A failed step returns a nonzero exit code. Run the Recorder scenario from the repository root.

```sh
ruvue test crates/ruvue-backend-ruvis/examples/Recorder.rv --engine v8 --scenario crates/ruvue-backend-ruvis/examples/recorder.json --json
```

## Projects and diagnostics

Discover Cargo.toml from the entry or working directory and read `[package.metadata.ruvue]`. Standalone App.rv and App.vue files still work. Use `ruvue metadata --json` to inspect dependencies, exports and assets.

Use `ruvue inspect kit::Greeting --json` to inspect an exported component by direct dependency key. The result includes source, version, props, defaults, events, models, slots and exposed members. Omit the qualifier for unique names. Unqualified built-in names always inspect the primitive.
