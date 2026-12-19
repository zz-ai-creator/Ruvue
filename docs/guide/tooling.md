# CLI and AI workflows

[简体中文](tooling.zh-CN.md) · [Docs](../README.md)

Use the CLI built from the same revision as the application. Resolve the project first. Read only the relevant sections of the [machine-readable reference](../reference/capabilities.json) before generating a patch.

```sh
ruvue capabilities --json
ruvue list --json
ruvue inspect select --json
ruvue context examples/rust-counter/Tags.rv --json
ruvue check examples/rust-counter/Tags.rv --json
ruvue test examples/languages/Rust.rv --scenario examples/languages/test.json --json
```

1. Use `elements` and `elementContracts` for tags, attributes, defaults and restrictions. Query `rustView.directives` for the native subset.
2. Check `cssLite` and `dynamicStyles` before writing a style. `cssProbes` is added by the documentation tool. Match the tag and value, then inspect diagnostics on your actual file.
3. Use `context` to read the entry and component contracts. Use `check` for validation and `test` to exercise a change. Treat warnings separately from errors. Verify focus and committed values as well as visible labels.

[CLI manual](../cli.md) · [Agent instructions](../../AGENTS.md) · [Reference maintenance](../development/m30.md)
