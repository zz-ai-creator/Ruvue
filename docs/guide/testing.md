# Input and accessibility

[简体中文](testing.zh-CN.md) · [Docs](../README.md)

```sh
ruvue test examples/hello-world/Rust.rv --scenario examples/hello-world/smoke.json --json
ruvue test examples/rust-tasks/App.rv --scenario examples/rust-tasks/test.json --json
```

The first scenario focuses Project name, replaces the selected text and verifies Reset. The second exercises Tab, typing, adding, reordering and removing rows. When a label and an editor share a name, add a role to the query. Use `assertFocused` for keyboard order and `assertSemantics` for committed values and accessible state.

Use `advanceMs` for virtual timers and `awaitTasks` for background results. To reproduce the [task screenshot](../media/tasks.png), run the second command with `examples/rust-tasks/showcase.json` as its scenario. It writes `tasks.png` in the working directory. [Scenario protocol](../automation.md) · [Narrator trials, Chinese](../m26-reader.zh-CN.md). Native role assertions alone cannot verify speech.
