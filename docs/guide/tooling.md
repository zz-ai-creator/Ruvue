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

[CLI manual](../cli.md) · [Agent instructions](../../AGENTS.md) · [Reference maintenance](../development/m30.md)

## Choose the contract by engine

This query reads the checked-in snapshot. The top-level `directives` inventory has six entries. For a Rust component query all ten entries in `rustView.directives`, including conditional siblings, text and slots. Use `rustView.scriptAdapter` for mixed boundaries. Check a TS or JS entry with its chosen engine before reusing a Rust example.

```sh
python tools/doc_query.py native input --property display
python tools/doc_query.py quickjs button
python tools/doc_query.py v8 select
```

Read required attributes, model types, events in the attribute list, defaults and limitations. An empty CSS sample list means untested for this pair. A warning may skip a declaration. Verify computed style and geometry in the scenario, then compare rendered pixels independently. Preserve the source library and failures. See the [tag reference](../reference/elements.md), [CSS probes](../reference/css.md) and [library measurements](../compatibility/libraries.md).
