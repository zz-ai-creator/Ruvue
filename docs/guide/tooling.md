# CLI and AI workflows

[简体中文](tooling.zh-CN.md) · [Docs](../README.md)

Use the CLI built from the same revision as the application. Resolve the project first. Read only the relevant sections of the [machine-readable reference](../reference/capabilities.json) before generating a patch.

```sh
ruvue capabilities --json
ruvue check examples/rust-counter/Tags.rv --strict --json
ruvue list --json
ruvue inspect select --json
ruvue context examples/rust-counter/Tags.rv --json
ruvue check examples/rust-counter/Tags.rv --json
ruvue test examples/languages/Rust.rv --scenario examples/languages/test.json --json
```

Use `check --strict --json` to return a nonzero exit status on reported layout (RV9101) or external CSS (RV9102) warnings. The warning severity and source locations stay intact. Byte offsets start at zero. Lines and Unicode character columns start at one. CSS recovery reports a summary with the first location. Strict checks cannot establish that every selector matched or that the result is visually correct. Follow with an actual mount and scenario.

1. Use `elements` and `elementContracts` for tags, attributes, defaults and restrictions. Query `rustView.directives` for the native subset.
2. Check `cssLite` and `dynamicStyles` before writing a style. `cssProbes` is added by the documentation tool. Match the tag and value, then inspect diagnostics on your actual file.
3. Use `context` to read the entry and component contracts. Use `check` for validation and `test` to exercise a change. Treat warnings separately from errors. Verify focus and committed values as well as visible labels.

[CLI manual](../cli.md) · [Agent instructions](../../AGENTS.md) · [Reference maintenance](../development/reference.md)

## Choose the contract by engine

This query reads the checked-in snapshot. The top-level `directives` inventory has six entries. For a Rust component query all ten entries in `rustView.directives`, including conditional siblings, text and slots. Use `rustView.scriptAdapter` for mixed boundaries. Check a TS or JS entry with its chosen engine before reusing a Rust example.

```sh
python tools/doc_query.py native input --property display
python tools/doc_query.py quickjs button
python tools/doc_query.py v8 select
```

Read required attributes, model types, events in the attribute list, defaults and limitations. An empty CSS sample list means untested for this pair. A warning may skip a declaration. Verify computed style and geometry in the scenario, then compare rendered pixels independently. Preserve the source library and failures. See the [tag reference](../reference/elements.md), [CSS probes](../reference/css.md) and [library measurements](../compatibility/libraries.md).

## Check a running view

Plain `check` validates contracts and type-checks native code where applicable. For a trusted application, use the same CLI to run the offline tree or replay a scenario. Both commands below execute application code. They cannot establish real window focus or assistive speech.

~~~sh
ruvue check tools/m35/Viewport.rv --mount --engine native --json
ruvue check tools/m35/Viewport.rv --scenario tools/m35/viewport.json --engine native --json
~~~

A dynamic accessible label can be empty even when its type is correct. Mount the initial state, then exercise its changes in a scenario. Use `--strict` to fail on reported CSS and layout warnings as well. Choose one application. The mounted modes cannot be combined with workspace checks, `--fast` or `--ui`.

### Check dependency evidence

* `toolchain.cli` gives the CLI package version. `applicationLock` lists matching workspace packages, including unused members. A differing version deserves investigation. It alone does not establish which runtime was linked.
* `toolchain.host` reports Cargo artifacts for the generated host, including fresh cache hits. A null report means this operation did not inspect those artifacts. Compare the Ruvue package versions with the CLI, then align the installed CLI with the application dependencies if needed. Use `check --ui --expect-host` for source identity.
* `host.complexScripts.available` checks the Ruvis SkParagraph and ICU data capabilities. `enabled` checks that both Skia packages enable `textlayout` without embedded data. Windows builds report the file name, size and SHA-256 in `host.icuData`. The default profile is `zh-en`. The host cache distinguishes profiles and explicit `--complex-scripts` requests. Verify segmentation, fonts and IME at runtime.

## Compatibility and troubleshooting

Start with `ruvue capabilities --json` from the matching CLI. A browser comparison establishes behavior only for the tested scenario.

| Symptom | Check in order |
|---|---|
| Build or component import fails | Locate the entry and direct dependencies with `ruvue metadata --json`. Check public names with `ruvue exports kit --json`, replacing kit with the project's alias. See [modules](../modules.md). |
| HTML attribute or Vue directive rejected | Check the [element](../reference/elements.md), then the [template rules](templates.md) and `rustView` for the language. Check declared props and root fallthrough on components. |
| CSS loads but looks wrong | Check the [declaration matrix](../reference/css.md), [value limits](../css-scope.md), selector, cascade, inheritance and layout. Successful import alone cannot establish visual parity. |
| Click ignored or cancellation ineffective | Check the [event interface](../reference/events.md), handler signature, disabled state and propagation phase. A notification received after dispatch cannot undo the action. |
| Element or geometry missing | Distinguish an unmounted node, an empty query and layout that has not arrived. Check [Web API timing](../script-api.md) and engine support. |
| Saving has no visible effect | Confirm `--watch`, then check [reload diagnostics](reload.md) and the host fingerprint before restarting. |

### Running multiple scenarios

Use `ruvue test App.rv --matrix cases.json --json` to compile one entry once and
run each case in a fresh host process. Use this option in place of `--scenario`.
Paths use the working directory just as they do for a single test.

```json
[
  {"id":"day","scenario":"open.json","theme":"light","scale":1},
  {"id":"night","scenario":"open.json","theme":"dark","scale":2}
]
```

Each case needs a unique nonempty ID and a scenario path. It may override
theme, motion, width, height and scale. Give screenshots separate paths to
retain each case. The CLI validates the matrix before compiling. A failed
case leaves later cases runnable. Each item in `cases` contains its `id`,
`exitCode` and single-test `result`. Any failed case fails the command.
A package default scenario is ignored when using `--matrix`. Each case supplies its own scenario.

For DPI comparisons, record the browser setup and select the corresponding
`pixelGrid` in a separate matrix case. With `"logical"`, CSS borders and
label baselines use the logical pixel grid, as with page-only DPR emulation
at 100% system scale. With `"device"`, borders, snapped viewports and painted
label metrics use the display grid. This requires Ruvis `device-pixel-grid=1`.
With Ruvis `page-pixel-grid=1`, logical previews also measure web editor
columns, line metrics and horizontal scrolling while typing on the page grid.
Glyphs still render at the target resolution. Neither option changes the
surface size or media queries.
The headless preview defaults to the logical grid. Older previews combined
device-width borders with logical label metrics. Keep their results separate,
especially at fractional scale. This choice does not change desktop windows.
