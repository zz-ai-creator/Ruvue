# CLI workflow

Run `ruvue api --json` to list mounted APIs or `ruvue api querySelector --json` to inspect the Rust and JS/TS bindings, limitations and errors. No project is required. Known unavailable browser methods return `unsupported`. Unknown names produce a diagnostic.

Use `.rv` for new components. Existing `.vue` and `.ruvue` files remain supported. See [Native Rust views, components and live updates](native-views.md) or run `ruvue run examples/rust-tasks/App.rv --watch`.

English · [Chinese (Simplified)](cli.zh-CN.md)

[Event interfaces](reference/events.md) · [Rust views](native-views.md) · [Host API](guide/script-host.md)

`ruvue new desk` creates a Rust counter without a script engine. Use `ruvue new desk --lang ts` or `--lang js` for QuickJS, adding `--engine v8` to select V8. Use `--git URL` to source the Ruvue dependencies from Git. Commit Cargo.lock to pin the revision. For direct Cargo builds of the Rust starter, run `ruvue prepare` before `cargo run` and after source edits. Existing projects keep their script language.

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

This development checkout uses the bundled Ruvis snapshot in `vendor/ruvis` with embedded ICU data. The CLI checks its source fingerprint before generating a host. This snapshot has no published package equivalent. For an explicit Ruvis path, the CLI checks `--ruvis-path`, manifest-relative `ruvis-path` and `RUVIS_PATH` in descending priority. Use a copy that matches the development snapshot fingerprint. A first run may need network access. Build from source using `cargo build --locked -p ruvue-cli`.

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

Desktop `build` and `run` accept `--renderer software|gpu` and default to `software`. On Windows, `ruvue run --renderer gpu --release --smoke` requests acceleration through `ruvis/gpu`. Ruvis selects the graphics backend and device and handles driver access. Its current Windows GPU implementation uses Vulkan and needs a compatible driver. Omit `--host-features` when requesting the GPU renderer. The `requestedRenderer` field in `build --json` records the request. Verify the active renderer on the target machine.

Rust and script-free views run natively. JS and TS run on a worker. Both `run` and `preview` open interactive windows. Add `--smoke` to exit after the first frame. Use `ruvue run --watch` for live Rust view and CSS edits.

`tree`, `render` and `test` run headlessly. Set `--motion reduce|no-preference|system` to select a motion preference. For `tree` and `render`, `--advance-ms 750` advances the virtual clock, including script timers, before sampling. The default is zero and the maximum is 3600000 ms. `--theme light` and `--theme dark` inject an appearance and synchronize a dark switch if present. Use `{"clickAt":[150,200]}` to click logical window coordinates. Discover every action and its argument example in scenario.examples from capabilities. Use `{"assertStyle":{"label":"Progress bar","width":96}}` for logical width or `background` for an RGB panel color. A failed step returns a nonzero exit code. Run the Recorder scenario from the repository root.

```sh
ruvue test crates/ruvue-backend-ruvis/examples/Recorder.rv --engine v8 --scenario crates/ruvue-backend-ruvis/examples/recorder.json --json
```

## Projects and diagnostics

Discover Cargo.toml from the entry or working directory and read `[package.metadata.ruvue]`. Standalone App.rv and App.vue files still work. Use `ruvue metadata --json` to inspect dependencies, exports and assets.

Use `ruvue inspect kit::Greeting --json` to inspect an exported component by direct dependency key. The result includes source, version, props, defaults, events, models, slots and exposed members. Omit the qualifier for unique names. Unqualified built-in names always inspect the primitive.
