# CLI workflow

English · [Chinese (Simplified)](cli.zh-CN.md)

Use `ruvue ir FILE --json` to inspect typed components, bindings, styles and source indices. The command-line backend overrides `backend` in `ruvue.json`. The standard build defaults to Slint. Build with `cargo build --locked -p ruvue-cli --no-default-features` for a Ruvis-only CLI.

## Ruvis

Check dynamic names, hiding, unmounting, list references and styles with the bindings scenario.

```sh
ruvue test crates/ruvue-backend-ruvis/examples/Bindings.ruvue --backend ruvis --engine quickjs --scenario crates/ruvue-backend-ruvis/examples/bindings.json --json
```

[Ruvue language and components](language.md) · `ruvue capabilities --backend ruvis --json` · `ruvue context FILE --backend ruvis --json`

Use a Ruvis development checkout with `desktop::run_with_frame`. Set the source directory using `--ruvis-path`, manifest-relative `ruvisPath`, or `RUVIS_PATH`, in descending priority. The fallback is a sibling `Ruvis` checkout. Build the CLI with `cargo build --locked -p ruvue-cli` and put its binary on PATH.

```sh
ruvue new Desk --backend ruvis
cd Desk
ruvue check --json
ruvue build --release --json
ruvue run
ruvue preview --width 480 --height 280
ruvue render --output preview.png --scale 2 --json
ruvue tree --json
ruvue test --scenario smoke.json --json
```

The starter records `"backend": "ruvis"`. Script-free views run natively. Scripts run on a worker using QuickJS by default or V8 via `--engine v8` or `runtime.engine`. Both `run` and `preview` open interactive windows. Add `--smoke` to exit after the first frame. Restart preview after edits.

`tree`, `render` and `test` run headlessly. `--theme light` and `--theme dark` inject an appearance and synchronize a dark switch if present. Use `{"clickAt":[150,200]}` to click logical window coordinates. Scenarios support `click`, `hover`, `press`, `release`, `key`, `advanceMs`, `assertVisible`, `assertHidden`, `assertDisabled`, `assertStyle` and `screenshot`. Use `{"assertStyle":{"label":"Progress bar","width":96}}` for logical width or `background` for an RGB panel color. A failed step returns a nonzero exit code. Run the Recorder scenario from the repository root.

```sh
ruvue test crates/ruvue-backend-ruvis/examples/Recorder.ruvue --backend ruvis --engine v8 --scenario crates/ruvue-backend-ruvis/examples/recorder.json --json
```

## Frozen Slint workflow

The [M7 execution model](m7.md) compiles UI to Slint and runs all user scripts on a worker. QuickJS is the default for scripts. Select V8 with `--engine v8` or `runtime.engine`. Script-free applications use a native host.

Start with one context query. Look up a component before using unfamiliar properties. Check the entry before building. The examples below assume the workspace binary is on PATH. Build it with `cargo build --locked --bin ruvue` from the repository root.

```sh
ruvue new Desk
cd Desk
ruvue context --json
ruvue inspect Button --json
ruvue check --json
ruvue test --scenario smoke.json --json
ruvue render --output preview.png --json
ruvue tree --json
ruvue build --release --json
```

## Implementation and acceptance

| Stage | CLI contract | Acceptance |
| --- | --- | --- |
| M3-1 | Default .ruvue and compatible .vue | Both entry and import extensions produce the same Slint. Vue runtime semantics stay outside this grammar. |
| M3-2 | context, capabilities | Reachable files, registered names, constraints, commands and feature boundaries. Static contract [1.0](static-v1.md) is frozen. |
| M3-3 | list, inspect TAG, themes | Read the active Slint registry and local import graph. Report signatures, required inputs, outputs, events, slots and supported CSS tokens. |
| M3-4 | check --json | Preserve original path, line, column, severity, code, message, suggestion and formatted diagnostic. |
| M3-5 | render | Software-render a PNG without desktop windows. |
| M3-6 | tree | Inspect the generated hierarchy and an array of live Slint elements with logical bounds, opacity, accessibility and available test properties. |
| M3-7 | test | Replay deterministic JSON actions. Stop on the first failed step and exit unsuccessfully. |
| M3-8 | build, render, tree, test | Reuse unchanged generated files and Cargo artifacts. Changing a child invalidates the compiled UI. |
| M3-9 | new DIR | Create a two-component project with an entry, manifest, ignore file and working interaction test. Reject existing destinations. |

## Projects

The CLI finds the nearest ruvue.json in the working directory or its ancestors. A minimal manifest is `{"entry":"App.ruvue"}`. Optional `libraries` maps namespaces to Slint files or directories. Manifest paths are relative to its directory. Without a manifest the CLI tries App.ruvue then App.vue in the current directory. Explicit file arguments override the entry. Use --entry FILE with inspect for local components. The CLI only traverses the selected entry's imports. Aliases are scoped to their importer.

Use --lib Kit=path/to/index.slint for ad hoc queries. Native inspect reports the underlying Slint interface. The bindable flag describes scalar callback support. Some methods and property types require native Slint code. Ruvue conveniences such as Button @click map to the actual clicked callback.

## Automation

JSON output uses schemaVersion 1, ok and command-specific fields. Check the exit status. RV0001 covers command and host errors. RV1000 covers general source errors, RV1001 unknown components, RV1002 missing or unwritable properties, RV1003 unresolved names, RV1004 type mismatches, RV1005 CSS errors and RV2000 Slint diagnostics. The front end stops at its first error. The rendered field preserves snippets and import chains. Context can return partial discovery information on an invalid project. Use check for backend validation.

Preview commands accept --width and --height in logical pixels, --scale up to 8 and --theme light, dark or system. Explicit dimensions replace fixed root dimensions only for preview. Rendering defaults to preview.png. The output limit is 32 million physical pixels. Tree structure describes generated elements and local component definitions. Live elements can include internal widgets and repeated instances. Geometry and accessible names may change with platform fonts.

The [Recorder scenario](../examples/recorder/smoke.json) exercises thirteen steps. Run it from the repository root with `ruvue test examples/recorder/Recorder.ruvue --scenario examples/recorder/smoke.json --json`. Each step has one action. click, assertVisible and assertHidden use exact accessible labels. Visibility checks test geometry and opacity without pixel occlusion analysis. key accepts Tab, Enter, Escape, Space, ArrowUp, ArrowDown or one character. advanceMs advances the simulated clock. screenshot writes a PNG relative to the working directory.

The first preview compiles a separate Rust host with a locked dependency graph. RUVUE_CACHE_DIR relocates the default target/ruvue cache. RUVUE_OUTPUT_DIR redirects generated hosts. Use distinct output directories for concurrent projects with identical entry names. A cached result means Cargo reported a fresh executable. Source parsing and validation still run. The [CLI tests](../apps/cli/tests/cli.rs) cover mixed entry formats, nested errors and cache invalidation. Run `cargo test --locked -p ruvue-cli --test cli -- --include-ignored --test-threads=1` to include native previews.

The optional [V8 adapter](m4.md#optional-v8-adapter) has its own workspace. Enable it with `--engine v8`.
