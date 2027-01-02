# Ruvue guide for coding agents

This file governs work on the Ruvue framework, its tooling, documentation and examples. For application development, start with the app's own `AGENTS.md` and [application workflow](docs/guide/workflow.md). The CLI copies [starter-agents.md](apps/cli/src/starter-agents.md) into new projects.

## Local Cargo builds

- From this repository root run `cargo ui-dev` for daily work (locked, incremental, no debug symbols). Use `cargo ui-debug` for full symbols in the separate `dev-debug` directory. Both keep debug assertions. The aliases build only the CLI. Build the application facade with its consumers in their workspace. Avoid combining CLI and facade builds unless testing that feature graph.
- Let Cargo validate its own fingerprints and lockfile. Never copy fingerprints or force reuse across feature sets. Workspace configuration is discovered from the working directory, so change to the project root before invoking Cargo. Explicit environment overrides still apply. Keep release and acceptance gates separate.

- Use standard Cargo commands from the workspace root. Optional local RuCache installations share dependency artifacts across worktrees of the same repository and isolate workspace builds by source fingerprint. Keep machine paths and cache setup outside the repository.
- Preserve explicit target directories, host provenance and isolated CI/release checks. A cache hit never replaces testing. With RuCache, use `RU_CACHE_TRACE=1` to inspect routing or `RU_CACHE=off` to bypass it.

### Local paired acceptance

- On Windows with RuCache installed, use the local tool's `host.py run A tools/<script>.py ...` and `run B` from the worktree root. Use A for the baseline and B for the candidate. Keep the same inputs, features and SDK for comparisons. For RA20/RA21 use `host.py ra20 <meter> <ruvis> A` or `host.py ra21 <meter> <ruvis> B`. Do not create per-run Cargo targets for warm comparisons.
- Use the routing policy in [managed_acceptance.py](tools/managed_acceptance.py). For example, with `$cacheTool` pointing to local host.py, run `python $cacheTool run A tools/br910/ra11.py --verify target/debug/ruvue.exe '@out'`. Only pass `@out` in a supported fresh directory position. It replaces the same slot's unmodified disposable output. Export durable evidence separately. For runtime breakdown use `capture <cli> @out --reference <dir>` followed by `@input` on the same slot. For RA18 replay pass `<log> @input <report>`. Do not point other tools at live slot outputs or use a failed or incomplete receipt.
- The local 50 GiB limit covers idle managed build groups across all three repositories. Leased groups are protected until release. Slot evidence under `target/bc-tools`, explicit export directories and private targets are outside that budget. Preserve cold-cache, wrapper-trace, private host provenance, CI and release checks. For explicit cache/target settings, CI, or machines without RuCache, use the original isolated command. Never substitute cached results for test execution.
- When adding a performance or acceptance runner, classify its ownership and isolation in the routing policy. Run `python -B tools/test_managed_acceptance.py` and `python -B tools/br910/test_meter_stage.py` after routing changes. Verify both slots and rerun affected checks with real inputs.

## Scope and feature freeze

- Keep changes inside Ruvue. Leave Ruvis and consumer repositories unchanged. Public behavior stays frozen after integration until an explicit project decision lifts the freeze.
- The only approved feature exception is the [DOM event migration](docs/event-dispatch.zh-CN.md). Follow its scope and retire conflicting legacy contracts without aliases or compatibility modes.
- Before integration, pin the actual revisions and identify the owner of each shared contract. Verify the combined revision before reporting acceptance.

## Framework development

- Use native Rust for component behavior. Prefer typed Rust ownership and direct calls. Keep the development view and generated Rust host consistent.
- Locate the owning package, its dependencies and tests before editing. Reuse existing mechanisms and keep a single owner for each contract. Avoid duplicate structures and unnecessary forwarding layers.
- Keep the core limited to presentation and necessary interaction. Delegate external capabilities to application-registered providers or independent crates. Document registration and failure in the machine contract. Diagnose missing providers on use, never silently fall back or perform implicit network I/O.
- Read `liteContract` in `ruvue capabilities --json` before generating UI calls. Inspect `ruvue api native --json` and validate reviewed native arguments with `ruvue api native.Document.getElementById --arguments '["editor"]' --json`. Only an explicit allow validates that specific native call. Web IDL Lite and Electron Lite cover only explicitly released UI subsets. Out-of-scope calls may fail. Deny missing or ambiguous members. Never infer availability from an audit row or an upstream API. See [the contract](docs/architecture/api-contract.zh-CN.md).
- Check the matching CLI's `capabilities --json`, `inspect` and `rustView` data before assuming support. For a versioned lookup use `python tools/doc_query.py native input`. Update discovery, documentation and focused tests together when behavior changes.
- When a local CLI build is needed, use `cargo ui-dev` and `target/debug/ruvue` (`ruvue.exe` on Windows). CLI hosts default to crates.io Ruvis unless explicitly overridden. Cargo desktop builds follow the Cargo graph.

## Module ownership

Follow the [ownership and dependency rules](docs/architecture/ownership.zh-CN.md) and [integration procedure](docs/architecture/integration.zh-CN.md).

| Owner | Responsibility |
| --- | --- |
| `ruvue-parser` | Outer component blocks, raw attributes and source positions |
| `ruvue-css` | CSS syntax, property values, media conditions and keyframes |
| `ruvue-compiler` | Resolution, template expressions, component contracts and diagnostics |
| `ruvue-view` | Shared view protocol, encoding and resource references |
| `ruvue-web` | Web contracts, event definitions, geometry and selector matching |
| `ruvue-backend-ruvis` | Lowering UI and styles to Ruvis |
| `ruvue-runtime` | Active sessions, state and resource lifetimes |
| `ruvue-build` and `apps/cli` | Cargo integration and CLI behavior, respectively |

## HTML, Web APIs, Vue and CSS

- Preserve source tags for selectors and HTML semantics for forms, accessibility and default actions. Follow the [element and event contract](docs/events-standard.zh-CN.md) and applicable Web specifications for timing, propagation and cancellation.
- Apply `popover`, `hidden`, `inert`, `tabindex`, `contenteditable` and `draggable` according to element eligibility within the approved scope. Diagnose unsupported cases. Check eligible and ineligible elements, keyboard, pointer, accessible names, roles, states and rejection of retired contracts.
- Use Vue 3 for template syntax, slots, fallthrough, component events and two-way bindings. Keep Vue syntax and renderer availability outside `ruvue-web::events`. That registry owns native event names, interfaces, field types, units and propagation flags.
- Maintain one Rust-first DOM dispatch core. Verify ordering, cancellation, model visibility, focus and teardown across hosts before adopting borrowing, caching or scheduling optimizations.
- Use CSS for layout and presentation. Reproduce library differences with a minimal independent fixture. Fix parsing, selectors, cascade, inheritance, computed values and binding in Ruvue. Document renderer gaps with the required interface. Use native outline offsets where available.
- Never special-case libraries, classes, components or parameter combinations. Preserve third-party CSS and original tags. Never tune geometry or colors to screenshots, simulate effects with unrelated primitives or relax acceptance criteria.

## Application and example work

Use the [application guide](docs/guide/start.md), [Rust views](docs/native-views.md), [templates](docs/guide/templates.md) and [state guide](docs/guide/state.md) for authoring details. Apply these rules to examples and generated projects too.

- Start with the smallest usable screen and interaction. Preserve the project's component library, aliases and generated Cargo hooks. Keep `.rv` scripts focused on reactivity and presentation. Put business decisions, authorization, storage and networking in testable Rust modules.
- Follow the [UI-first workflow](docs/guide/reload.md). When testing locally, capture `hostFingerprint` with `ruvue check --ui --json` before editing and compare with `ruvue check --ui --expect-host HASH --json`. Prefer template and CSS changes in the same watch process. Aim for zero recompiles, links and restarts after startup. Explain rebuilds and measure compiler activity directly.
- Respect [public package boundaries](docs/modules.md), explicit exports and Cargo aliases. Verify both library and consumer. Run `ruvue prepare` before Cargo for `ruvue::prepared!()` projects. Follow [shared styles](docs/stylesheets.md) and check theme overrides in both themes.
- Use [Cargo dependencies](docs/modules.md) for shared code and [native host commands](docs/guide/native-host.md) for desktop operations. Handle errors and release subscriptions and handles on unmount. Window commands are queued after first presentation. Offline tests cannot verify a live window.
- Use [surface](docs/surface.md) for completed frames. Keep decoding and editing in the producer. Prefer bitmaps for CPU content and snapshots. Offline trees verify layout only.

## Verification and evidence

Framework acceptance must be self-contained. Use checked-in Ruvue examples, synthetic data and fixtures. Never require an external business application, its checkout, assets, credentials or build outputs. Preserve the pinned renderer and declared toolchain dependencies. See the [application scenarios](docs/application-acceptance.zh-CN.md).

Follow the [verification guide](docs/verification.zh-CN.md). Honor cloud-only requests throughout this workflow. Never start a local full regression automatically or retry cloud failures locally.

| Context | Required scope |
| --- | --- |
| Local development when permitted | L0 formatting and incremental checks, focused L1 package tests and relevant visual cases. Report uncertain impact to CI. |
| Main and development pushes | [Automatic selection](tools/ci_scope.py) over the complete push, including deletions and both sides of moves. Development branches also include changes since the merge base with `origin/main`. |
| Documentation | Check ordinary Markdown and published images, video, JSON and CSV in `docs/media/` lightly. Keep fixtures and baselines outside that directory. Regenerate API references for comparison when selected. |
| Mixed changes | Combine editor tests and builds, example scenarios, affected packages, reverse dependencies and domain-specific host checks as applicable. |
| Full L3 | Unknown impact, missing history, shared contracts, dependency or CI changes, release branches, PRs, merge groups, manual Verification and daily runs. |
| Release L4 | Version tags require full verification, packaging and release tests. Retain platform CI and dedicated GPU, native input and IME checks. |

- For [application scenarios](docs/guide/testing.md), inspect diagnostics, test invalid inputs and private exports, and confirm live interactions in the same OS window. Compare development and generated Rust hosts. Report unobserved behavior as pending.
- Baseline template evaluation with Rust parents and children, `--engine native` and `requiresVm: false`. Use native Rust fixtures for Ruvue behavior. Keep browser and Vue references independent of the product runtime. Remove obsolete execution paths, examples, tests, documentation and CI entries together. For view-only changes verify warm updates with `python tools/check-rust-view.py <CLI> --cargo` and a Rust script edit as a positive control.
- Preserve workspace tests, strict Clippy, all ignored CLI host tests, event and browser checks. Keep browser-default tests in scope and editor, bidi, paragraph and Inspector build checks in projection. Report pinned Windows Gallery and live Inspector evidence separately from hosted builds.
- Follow the [CSS batch scope](tools/css-compat/batch/README.md). Use a debug CLI and fresh app state for focused cases. Report cases and isolated gates separately. L3/L4 run the grouped CSS seal once inside desktop. Preserve all six libraries, Chrome, Rust development and generated hosts, compiled templates, CLI diagnostics and packaging. Check manifests and both baseline host traces before replacing any gate.
- For new or regenerated visual references, explicitly set the same named font family, size, weight, style and line height on the Chrome and native sides, including controls. Check font files, actual face and glyph coverage before full capture. No system defaults. Test generic family mapping and fallback separately, retaining raw output and comparing explicit matching faces.
- Follow the [visual acceptance policy](docs/verification.zh-CN.md#视觉验收). Check original CSS, layout, solid colors and unchanged host pairs independently. Separate importability, applied styles and visual parity. Distinguish exact equality from passing against two fixed images. Archive raw deltas and unresolved reproductions. Never refresh baselines from failing candidates or retry until green.
- Isolate writable build directories per worktree. Reuse only proven results with matching inputs and settings. Follow the fingerprint rules below. Retain machine-readable evidence and report the revision, checks run, reused, skipped or pending, elapsed time, warnings and failures.

## CI fingerprint rules

- Only Verification may reuse desktop L3 on an identical SHA, renderer, toolchain, environment and inventory. Accept only digest-checked, unexpired Actions artifacts from successful full push runs on main or release/X.Y. Never extend the original 72-hour lifetime. A missing or invalid receipt triggers cold verification.
- Build each shared desktop CLI once. Start Rust checks, native hosts, runtime probes and offline compilation as soon as the debug CLI is ready. Check the debug digest for early jobs and both CLI digests for release consumers. Keep CSS core, geometry, independent scenarios and interactions separate and reassemble probes in baseline order. Build the locked CLI test binaries once against the debug build, verify digests and the checkout root on all three isolated host jobs, and execute the complete ignored inventory. Without an environment fingerprint run Cargo directly. Run the Web workspace tests with CSS core and require both the workspace and lifecycle evidence. Keep three runtime jobs. Check Cargo target coverage and keep ignored tests single-threaded per runner. Bind early Chrome references to the current run and verified environment. Limit generated replay to three fresh child processes per pack, then run ordered visual and cross-case checks. Distribute generated CSS host compilation by intact packs. Require disjoint producer receipts and a separate replay runner. Count actual verified binary hits separately from test results. Always replay every cold case against fresh oracles. Never skip a failed partition. Join only complete, disjoint evidence from the same run, revision, pinned renderer and required CLI versions.
- Preserve all stages and report their source. L4 always executes offline packaging and release tests. Run reference, portable, projection and dedicated device checks independently. A scoped run cannot issue a release receipt.
- Cache only self-contained stable Chrome references. Bind them to browser, fonts, DPI, fixture and capture policy. Pooled offline hosts additionally require matching generated Rust, manifest, resolved lockfile and executable. Execute all scenarios on partial hits.
- PRs, manual runs and the daily schedule run cold. Compare daily inventory and pixels with a matching receipt when available. Fail on drift. Never update baselines to hide a difference. Keep timing, build counts and hit evidence in verify-desktop.

## Synchronized verification

- For an identical release branch update, push main first. After its full L3 succeeds, fast-forward the release branch to that exact commit. A release push may reuse only a successful first-attempt main push less than 72 hours old from this repository and verification workflow with matching SHA and complete gate, reference, desktop, projection and Linux jobs. Recheck Markdown on a verified release sync. Missing evidence, a scoped main run or concurrent pushes require full release coverage.
- Scheduled and manual runs and version tags never take this shortcut. Daily branch pushes, PRs and merge queues use Ubuntu for portable checks. Scheduled runs, manual Verification and v* tags require Ubuntu, macos-15 ARM64 and macos-latest. Retry failed jobs once only if all failed prerequisites are macOS jobs that GitHub confirms never acquired a runner. Never mask failures or skip a required platform.

## Delivery and release lines

- Push reviewed changes directly to `main` with a normal fast-forward push. PRs are optional. Return the SHA, CI link and pending checks without waiting unless requested. Never force-push or delete main. Report failures and fix forward.
- Scoped feedback cannot authorize publishing. Require successful Ruvue Gate and reference checks on the exact release revision, L4 on its version tag and dedicated hardware evidence. Missing, skipped or failed required checks block release.
- Maintain a `release/X.Y` branch per minor line. For each stable release including X.Y.0, create an immutable annotated `vX.Y.Z` tag at its release commit. Keep applicable fixes on both main and the current release branch, preferably by fast-forwarding to the same commit. After divergence, port only applicable fixes and verify both lines. Keep next-version features on main. Preserve historical branches and tags. Never force-push release history. Pre-release artifacts retain the full pre-release identifier.
