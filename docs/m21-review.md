# M20–M21 architecture review

This document records the M21 milestone. For subsequent changes see [Native Rust views, components and live updates](native-views.md).

[简体中文](m21-review.zh-CN.md) · [Usage and reproduction](m21.md) · [Roadmap](rust-first.md)

## Decision

Retain the Rust-first direction and pause at M21. A single root component can bind a Vue-style template to an ordinary Rust module. Changing a view does not force registered behavior to recompile. This supports further design work on forms and lists. Keep the current engine default. Library migration and large-app performance remain open.

## Boundaries

1. **Templates and styles** reuse the SFC reader, normalization, Oxc expression parser, CSS Lite and Ruvis layout. The small `ruvue-view` crate defines typed expressions and conditional projections. The compiler resolves field indices. The host validates the catalog and types, and reads each referenced getter at most once per settlement. `v-if` skips inactive projections. `v-show` still evaluates its contents.
2. **Rust behavior** comes from declarations parsed with `syn`. Changes to view references and source offsets leave registration unchanged. Rust checks types and borrowing. A nested module accesses private state. The application can import the generated `views` marker using ordinary `use` syntax.
3. **Runtime** uses M20 `Worker::mount` to construct the instance on the worker thread. `Behavior` receives actions and returns patches. Instance identity is independent of revisions. Stale targets fail and failed batches publish no partial output. External side effects cannot be rolled back. Private state stays local. Existing `Session` runs behind the same contract with QuickJS or V8.
4. **Build** reuses the M14 single-document host. The CLI maintains a Cargo unit for the same entry, configuration and dependencies. `prepare` writes `app.rs` and `app.rvui` for a Cargo application. A view edit changes the document alone. A new process reads that document. Ship both files for standalone applications. Existing specialized generation remains available to legacy applications.
5. **Vue and code generation** use familiar syntax with a discoverable CLI subset and source diagnostics. The optional Vue 3.5.22 test compiles and runs four identical templates. Executing the JS output of the Vue DOM compiler would require a JS runtime even for Rust behavior. Keep the official compiler as a comparison tool. Division, conversions, arbitrary calls, components and lifecycle still differ.

## Observations

Windows x64 with Ruvis `9556ea4`. Single samples taken during other regression work. Build, scenario and desktop measurements have different boundaries. No percentile claim follows from this run.

| Edit | Rust units compiled | App links | Observation |
| --- | ---: | ---: | --- |
| Text, hierarchy, external CSS, first getter use, action rebinding, expression | 0 each | 0 each | All six scenarios passed. Host hash prefix `16a7ccc484` and timestamp stayed fixed |
| Invalid field, invalid action and recovery | 0 each | 0 each | Two source errors and reuse of the working host |
| Function body, then action rename and rebind | 1 each | 1 each | Same application unit, fresh dependencies. CLI transactions 1368 / 1856 ms |
| `prepare` plus Cargo, template and CSS edits | 0 each | 0 each | Source and binary hashes and timestamps stable, document updated. Binary `8956c1d5c5` |
| Function edit in the same Cargo project | 1 | 1 | Only `rust_counter` |
| Release text and CSS | 0 each | 0 each | Binary `a06d809a` fixed. Views `a54fc46e → 8bbe5a1f → 76464554`. Invalid binding kept the previous document |
| Release function body | 1 | 1 | Binary `717cf60c`, about 9.4 seconds including smoke launch |

`tools/check-rust-view.py` uses `RUSTC_WRAPPER` to record `--crate-name` and `--emit=link` and checks Cargo freshness, hashes and modification times. It counts `rustc --print` target queries separately. Release evidence comes from `build --release --json`, executable and document hashes, and smoke launches. A temporary Cargo project initially overwrote another binary with the same name. The audit now uses an isolated target directory and passed on rerun.

An instrumented temporary Cargo project measured `Instant` from `main` to the first presentation callback. Text, CSS, body and contract changes took 392 / 338 / 2458 / 2876 ms to build. First presentation took 97.4 / 88.9 / 90.9 / 90.6 ms respectively. The separate probe was excluded from production hashes and did not measure process creation or display scanout.

- Alias, struct and external module variants passed `check`, eight scenario steps, `tree` and `render`. All three PNG hashes start with `69e256a16ab3716`. The 19-step interactive example covers focus, lazy branches, keyboard input, dynamic CSS and reset. Windows UI Automation invoked the CLI and Cargo desktop buttons twice, observing Count 0 then Count 2 and Double 4 on the same window for each build.
- Counter, controlled rejection, list events and keyboard routing produced 120 matching steps across QuickJS and V8. The `steps/events/ok/diagnostics` fields matched `96e3f34`. Native rejection includes `Locked.rv → LockedField.rv`. The external parse error mapped to `counter.rs:2:8`. Inline `rustc E0425` mapped to `Counter.rv:12:36` after template changes.

The final workspace run passed 136 tests. Running the ignored CLI host suite separately passed 31 tests. Formatting and workspace Clippy with warnings denied passed. The example in the usage guide passed a four-step scenario.

## Risks and next gates

| Area | Review |
| --- | --- |
| View protocol | One document per process. In-process updates would need validated atomic installation, state retention, retirement of old events and cache cleanup. The loader assumes a trusted artifact. |
| M22 state | All active projections still run per batch and produce scalar values. Measure large strings, nested conditions and rapid input. Prioritize models, keyed lists, undo, rejection and asynchronous generations. |
| M23 composition | The marker proves single-package import resolution. Props, slots, emits, factories, lifecycle, identity and explicit cross-package visibility still need tests. Registration currently includes private signatures. |
| M24 script adapters | Shared worker boundary demonstrated. Mixed trees, reentrancy and lifecycle ordering remain open. Some legacy routing still lives in host generation. Require two-way parent and child traces before merging lifetimes. |
| M25 scale | A script change rebuilds and links the application. Evaluate splitting a stable host library from behavior modules with real input and large lists before introducing a dynamic ABI. |
| M26 tooling | Cargo requires explicit preparation. Primary source diagnostics map back to script code. Macro expansions, generated glue and direct Cargo errors may point at generated files. Review multi-span mapping, aliases, concurrent delivery, validation and editor support. |
| Existing work | No claim for other platforms, GPU delivery, real screen readers or full Vue parity. Rufluent integration remains paused. M19 strict pixel failures and QuickJS interruptions remain open. |

The single-root path has reached its M21 review point. No M22 implementation is included.
