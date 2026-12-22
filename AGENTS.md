# Ruvue guide for coding agents

## Feature freeze

Follow the [module ownership rules](docs/architecture/ownership.zh-CN.md). Keep existing public behavior frozen. Limit changes to the Ruvue repository. Finishing integration does not lift the freeze. Resume expansion only on an explicit project decision.

For subsequent integration, pin the actual revisions, name the owner of any shared contract, and verify the combined candidate before treating it as accepted. This review does not change the release-line policy.

## DOM event architecture

The approved [DOM event contract](docs/event-dispatch.zh-CN.md) opens only this event migration under the feature freeze. Keep native event names, interfaces, field types, units and propagation flags in `ruvue-web::events`. Keep Vue syntax and renderer availability outside that registry. Use one Rust-first DOM dispatch core, HTML default actions and Vue 3 template and component semantics. Keep behavior independent of consumer libraries and retire conflicting legacy contracts.

Internal representation, borrowing, caching and scheduling are Rust implementation choices. Observable behavior must honor the Web contract. Verify ordering, cancellation, model visibility, focus and teardown across hosts before adopting an optimization.

## Standing architecture and review rules

1. **Build the UI first.** Start a feature with its smallest usable screen and interaction, using the existing state and action contracts. For UI updates and fixes, prefer template and CSS edits in a running watch session. Aim for zero Rust compilation, linking and host restarts after startup. If a change needs a new native contract, explain why and validate the necessary rebuild.
2. **Keep `.rv` scripts focused on reactivity.** Bind state, derive presentation and delegate events. Put business decisions, authorization, persistence and network operations behind independently testable Rust APIs. A useful review question is whether a rule would still apply without a screen. If so, move it out of the view. Small presentation helpers can stay local.
3. **Preserve standard markup and separate responsibilities.** Use CSS for presentation and layout. Use HTML elements and attributes for semantics, forms, accessibility and default actions. Prefer standard HTML markup and official Vue syntax wherever applicable. Preserve source tags for selector matching and preserve accessible roles, names and states. Implement `popover`, `hidden`, `inert`, `tabindex`, `contenteditable` and `draggable` across their standard sets of eligible elements, respecting element-specific rules. For standardization, follow [the element and event contract](docs/events-standard.zh-CN.md). Derive event types, timing, propagation and cancellation from HTML, WHATWG DOM and the relevant Web specifications. Use Vue for templates, slots, fallthrough, component-specific events and two-way bindings. Use Rust Web APIs for complex interactions. Remove conflicting custom contracts without legacy aliases or compatibility modes. Diagnose unsupported behavior explicitly. Never compensate for a particular library or component.

During design and review, check the original markup on representative eligible and ineligible elements. Verify selector matching, keyboard and pointer behavior, accessibility and rejection of retired contracts. Record gaps with a library-independent reproduction. Use the capability reference to determine current support.

Review all three rules for features, fixes, examples and generated projects. Report which checks ran, what was observed in the live UI, and why any rebuild was necessary. Never infer a compiler count from matching fingerprints alone.

## Development workflow

For UI work follow the [UI-first workflow](docs/guide/reload.md). Record `ruvue check --ui --json` before editing, then pass its hostFingerprint to `ruvue check --ui --expect-host HASH --json`. Keep the same watch process. Prefer template and CSS edits. Keep reactive state, display adapters and event handlers in the component, and put business rules in testable Rust modules as in [Shipping](examples/shipping/src/App.rv). Do not change script language to avoid a rebuild. Submit logic and dependency changes for full GitHub validation.

Build the UI in `.rv` with CSS Lite. Preserve the project’s script language. For `<script lang="rust">` follow [Native Rust views](docs/native-views.md) and the `rustView` subset of `ruvue capabilities --json`. Use named Rust actions and getters. Keep the view document separate from compiled behavior. Run `ruvue prepare` before Cargo for projects using `ruvue::prepared!()`. JS and erasable TypeScript run on a worker in QuickJS or V8 and can use a native adapter. Cargo owns dependencies, package identities and linking.

[Templates and reactive values](docs/guide/templates.md) covers writable models, derived values, list identity and a shared Rust and TypeScript test scenario.

## Start with the current project

1. Locate the owning `Cargo.toml`, its `[package.metadata.ruvue]`, entry and direct dependencies. Keep existing aliases, engine, renderer, styles and component conventions. Use `--manifest-path path/to/Cargo.toml` or `-p NAME` when selection is ambiguous.
2. Query the **matching CLI** before guessing a tag, prop, event, import or CSS feature. Run only the queries relevant to the change.
3. Build one working slice with a visible result and one interaction. Check it before duplicating a pattern across components. Keep the scenario as a regression test.

| Need | Command |
| --- | --- |
| Supported tags, directives, CSS and scenario operations | `ruvue capabilities --json` |
| Built-in element contract | `ruvue inspect button --json` |
| Project graph and actual entry | `ruvue metadata --json` |
| Source files and component contracts | `ruvue context src/App.rv --json` |
| Public library API, substituting its Cargo alias | `ruvue exports kit --json` |
| Props, slots and events of one library component | `ruvue inspect kit::Card --json` |
| Native calling convention and limits | `ruvue exports ruvue/bridge --json` |
| Configuration keys | `ruvue schema --json` |

In this repository build the CLI with `cargo build --locked -p ruvue-cli`. Use `target/debug/ruvue` (Windows `ruvue.exe`) if PATH points to another version. Ruvue CLI host builds resolve the renderer dependency from crates.io by default. Only explicit `--ruvis-path`, manifest `ruvis-path` or `RUVIS_PATH` overrides use local source. Cargo desktop builds use the Cargo dependency graph. For a new app run `ruvue new desk` and enter the generated directory. Use `--git URL` for a portable Git source. Keep the generated main.rs and build.rs hooks.

## Minimal Rust application

```vue
<script lang="rust">
type State = i32;

fn increment(n: &mut State) {
    *n = n.saturating_add(1);
}
</script>

<template>
    <window title="Counter" width="320px" height="180px">
        <div class="stack">
            <text>Count {{ state }}</text>
            <button @click="increment()">Increment</button>
        </div>
    </window>
</template>

<style scoped>
.stack { display: flex; flex-direction: column; padding: 16px; gap: 8px; }
</style>
```

Save as `App.rv`. Run `ruvue test App.rv --engine native --scenario smoke.json --json` with the following `smoke.json` in the same directory.

```json
[{"assertVisible":"Count 0"},{"click":"Increment"},{"assertVisible":"Count 1"}]
```

## Authoring rules

- Prefer `.rv`. The same subset works in `.vue` and legacy `.ruvue` files. Keep one template. Use a window at the app root and a reusable element at a component root. Built-ins are lowercase. Import library components explicitly.
- In Rust components use `State`, declared `Props`, writable `Models`, `Emit` events and local imports such as `use crate::views::Entry;`. Keep complex calculations and multi-step handlers in Rust. Prefer named actions and typed event arguments.
- In JS/TS components use setup primitives, `.value` in script and field names in templates. Declare inputs with `defineProps`, defaults with `withDefaults`, writable bindings with `defineModel`, events with `defineEmits` and public instance members with `defineExpose`. Use `computed<T>` for derived values. Avoid DOM globals, npm resolution and assumptions about a browser event object.
- Use `v-if` for mounting and `v-show` for visibility where supported. Give lists stable keys. Rust views support nested keyed loops, including `<template v-for>` with multiple element children. In JS/TS views, extract a child component for nested repetition. Dispose subscriptions and long-lived resources on unmount.
- A built-in button uses `@click`. Verify a library button independently. Respect the UI library selected by the application.
- A div defaults to block layout. Set `display: flex` before using flex container properties, or `display: grid` for grid. Fix RV9101 at the owning declaration. Use explicit dimensions with units. Prefer tokens and shared rules to cloned components.
- Use `import "./theme.css"` for global rules, `<style scoped>` for local rules and `@import` before ordinary CSS rules. Check the computed effect in both themes when overriding shared styles. Use a terminal `:deep()` for child internals or a whole `:global()` selector in scoped CSS. Declare named layers before importing them. See [Shared styles](docs/stylesheets.md) and the [typography example](examples/typography/App.rv) for reusable presets.

## Imports and package boundaries

| Use | Example |
| --- | --- |
| Local component | `import Card from "./Card.rv"` |
| Local helper | `import { format } from "@/format.ts"` |
| Local native function | `import { rename } from "./window.rs"` |
| Public symbols | `import { Card, format } from "kit"` |
| Explicit public submodule | `import { initial } from "kit/options"` |
| Public stylesheet | `import "kit/theme.css"` |
| Image | `<img src="@assets/logo.png" alt="Logo" />` |

Resolve paths from the declaring file. `@/` defaults to src and `@assets/` to assets. Respect package-specific aliases. Use forward slashes and explicit local extensions. For dependencies use the direct Cargo alias and published names. Never guess a dependency source path or import its private transitive dependencies.

For library authors, use explicit named re-exports in `src/index.ts`. Example: `export { default as Card } from "./Card.rv"`. Declare public submodules with `modules`. Expose whole scripts, styles and images only intentionally. Retain the Cargo links and build-script forwarding setup. Verify the consuming application as well as the library.

## Native extensions

1. Look for an existing public export. Otherwise add the ordinary Rust dependency to the owning Cargo package. Adapt only the functions the script needs in a local, single-file Rust module. Leave the dependency and generated host untouched.
2. Mark safe, concrete public free functions with `#[ruvue::export]`. Import the file directly. Avoid declaring it again with Rust `mod`. Use owned strings, bool, small integers, floats, tuples and `Result<T, String>`. Catch thrown errors and rejected Promises in script.
3. For a live window, use the host re-export `ruvue::ruvis`. A first parameter `ctx: &ruvue::Context` or `ctx: ruvue::Context` is injected. Omit it in JS. Call `ctx.window()?` after first desktop presentation. A successful command means queued. Offline tests have no window.
4. Export `async fn` for background work and await it in JS. A library requiring a reactor must supply one. Use `ctx.emit("progress", value)?` and `import { on } from "ruvue/bridge"`. The function returned by `on` unsubscribes. Use `ruvue::Handle<T>` for shared Rust objects and call `dispose()` when done.
5. Native imports require a compiled host. Keep development host selection on auto. Use `ruvue cache info --json` for build diagnostics. On Windows, V8 error 1314 can require moving CARGO_TARGET_DIR to the Cargo registry drive.

## Verify before reporting completion

```sh
ruvue check --json
ruvue test --engine native --scenario smoke.json --json
ruvue tree --json
ruvue render --output preview.png --scale 2 --json
```

Adapt filenames and engine to the project. Inspect diagnostics even when the command succeeds. Fix the first source error and rerun the failing command. Include negative cases for private exports and invalid inputs. For engine-independent bridge changes repeat the scenario with `--engine v8`. Verify native behavior in a real window with `ruvue run` or `cargo run --locked`. Confirm the same OS window before and after the action. Report actual observations, untested paths and remaining warnings.

## When changing Ruvue itself

Use Rust components as the baseline for every template evaluation. Verify the native host with `--engine native`, check `requiresVm: false`, and use Rust parents and children when testing composition. Consult `ruvue capabilities --json` under `rustView`. JS/TS scenarios and Vue syntax comparisons provide extra compatibility coverage only. For view-only changes run `python tools/check-rust-view.py <CLI> --cargo` to verify changed output and zero Rust compilation or linking after warm-up. Include a Rust script edit as a positive control. See the [native binding fixture](apps/cli/tests/fixtures/rust/bindings/App.rv).

Keep syntax and resolution in ruvue-compiler, UI lowering in ruvue-backend-ruvis, Cargo integration in ruvue-build, session behavior in ruvue-runtime and CLI behavior in apps/cli. Keep engine-specific code in the engine adapters. Update capability discovery, documentation and focused tests with behavior changes.

### Verification levels

Use [the verification guide](docs/verification.zh-CN.md) and `pwsh -File tools/verify.ps1 -Level L1 -Plan` to inspect the selection. The feature freeze remains in effect.

- For focused CSS development use `./tools/verify.ps1 -Level L1 -CssCase grid_lines` or select `relations/paths`, `computed` or `all`. See the [batch scope](tools/css-compat/batch/README.md). Report selected scenarios separately from isolated gates. Use the debug CLI and fresh application state. Keep V8 and QuickJS results separate. Batch success covers the selected cases only. L3/L4 run the grouped CSS seal inside desktop once. Preserve Chrome, dual-engine, generated Rust, compiled-template, CLI diagnostic and packaging coverage. Keep isolated gates for distinct contracts. Verify the case manifest and both baseline host traces before replacing any gate.
- During editing use L0 for formatting and incremental checking. Use L1 for direct package tests. Add a relevant visual case for layout changes. A manually specified package or case is a focused probe only.
- Default to local L0 and focused L1 only. If no safe selection exists, select an explicit probe and report the unresolved impact to CI. Never start a local full regression automatically. Respect any request to run exclusively on GitHub.
- Push reviewed commits directly to main with a normal fast-forward push. PRs are optional. Return with the SHA, CI links and pending checks. Main and development pushes use tools/ci_scope.py over the entire before..head push including deletions and both sides of moves. Development branches also include changes since the origin/main merge base. Never retry cloud failures with a local full run.
- Reserve docs/media/ for published images, videos and data (JSON or CSV). These use lightweight document checks. Keep executable fixtures, baselines and generated API references outside that directory.
- Combine matching checks for Markdown and media, generated references, editor builds/tests, example scenarios and affected Rust packages including reverse dependencies and domain-specific host checks. Review selected and skipped jobs in the Actions summary. Scoped feedback cannot authorize publishing.
- Unknown scope, missing history, shared contracts, dependency or CI changes, release branches, PRs, merge groups, manual Verification and daily runs require full L3. Never force-push or delete main. Report CI failures and fix forward. Require successful Ruvue Gate and reference checks on the exact release revision plus L4 on its version tag before publishing. Missing, skipped or failed evidence blocks release. Keep workspace tests, strict Clippy, all ignored CLI host tests, standalone V8, event and browser checks.
- Release owners run L4, platform CI and dedicated GPU, native input and IME checks. Nightly jobs retain full coverage. Missing hardware or CI results must be reported as pending.
- Keep writable build directories isolated per worktree. Reuse local passes only for matching inputs and settings. Never reuse failures or replace L3/L4 with cached success. Report revision, executed, reused, skipped and pending checks, elapsed time and failures. Keep the machine-readable report with the test evidence.

## CSS compatibility in Ruvue

Use third-party CSS libraries to find general gaps and run integration regressions. First reproduce a difference without the library. Fix parsing, selectors, cascade, inheritance, computed values and binding in Ruvue. Document native rendering and input gaps with a minimal reproduction and the interface Ruvue needs. Use the renderer’s outline offset API when available. Never emulate it with backgrounds or shadows.

During development, review and acceptance, prohibit exceptions keyed on libraries, classes, components, specific parameters or combinations. Never tune offsets, scales or colors to screenshots, substitute unrelated effects, rewrite or trim third-party CSS, change template tags to dodge a gap or relax acceptance criteria. Keep unresolved differences with their reproducer and results. Verify fixes with general tests and retain all six library and browser comparisons. Report importability, applied styles and visual parity separately.

Keep the editor, bidi, paragraph and Inspector build checks in the required projection job. Browser-defaults gate tests run in scope. Report the pinned Windows gallery and live Inspector session separately from hosted builds.

GitHub desktop uses the [visual acceptance policy](docs/verification.zh-CN.md#视觉验收). Check the original CSS, layout, solid colors and unchanged host pairs independently. Report exact equality separately from a successful comparison against two fixed reference images. Archive raw deltas. Never refresh a baseline from a failing candidate, silently retry until a pass, or send a failed CI run back to a local machine.

## Native presentation

Use [surface](docs/surface.md) only for completed frames. Keep editing and decoding in the producer. Prefer bitmap for CPU content and snapshots. Use [texture](docs/texture.md) only for a matching Windows GPU host with explicit opt-in. An offline tree verifies layout, never GPU pixels.

## Reference map

- [Language](docs/language.md) · [Elements](docs/reference/elements.md) · [CSS](docs/stylesheets.md) · [Images](docs/images.md)
- [CLI](docs/cli.md) · [Scenarios](docs/automation.md) · [Caching](docs/build-cache.md)
- [Cargo](docs/cargo-apps.md) · [Public modules](docs/modules.md) · [Native Bridge](docs/native-bridge.md)
- [Component library and consumer](examples/source-packages) · [Native example](examples/native-bridge) · [Workspace](docs/workspace.md)

For a versioned capability lookup run `python tools/doc_query.py native input` from the repository root. Replace the engine and tag for other entries. Follow [the verification workflow](docs/guide/tooling.md) and check actual interactions before reporting support.

## Release lines

Maintain a `release/X.Y` branch per minor line. For each stable release including X.Y.0, create an immutable annotated `vX.Y.Z` tag at its release commit. Keep applicable fixes on both main and the current release branch, preferably by fast-forwarding to the same commit. After divergence, port only applicable fixes and verify both lines. Keep next-version features on main. Preserve historical branches and tags. Never force-push release history. Pre-release artifacts retain the full pre-release identifier.
