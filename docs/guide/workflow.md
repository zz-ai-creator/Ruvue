# Build and test a task list

[简体中文](workflow.zh-CN.md) · [Docs](../README.md)

Use the [CLI built from this checkout](start.md). Run commands from the repository root. For the [parent](../../examples/rust-tasks/App.rv) and [editor](../../examples/rust-tasks/Entry.rv), keep both files together. Start with the native engine.

```sh
ruvue check examples/rust-tasks/App.rv --json
ruvue test examples/rust-tasks/App.rv --engine native --scenario examples/rust-tasks/test.json --json
ruvue run examples/rust-tasks/App.rv --watch
```

1. Tab to Tasks and type Alpha. The draft appears before submission. Inspect the binding in the [component walkthrough](components.md).
2. Add Alpha and Bravo. Reverse the rows. Bravo moves to the top. Finish Alpha to verify that the action follows the task ID after the move. Remove both to check the empty branch.
3. Edit the gap in Entry while watching. Keep the row IDs stable and verify the draft survives. For script edits consult [reload rules](reload.md).
4. Stop the window. The first six actions below can be saved as a separate scenario. Use the complete [21-step file](../../examples/rust-tasks/test.json) for regression.

```json
[
  {
    "assertVisible": "Tasks (0)"
  },
  {
    "key": "Tab"
  },
  {
    "assertFocused": "Tasks"
  },
  {
    "type": "Alpha"
  },
  {
    "assertVisible": "Draft Alpha"
  },
  {
    "click": "Add"
  }
]
```

## Diagnose a failed edit

In a copy of [the Rust counter](../../examples/counter/Rust.rv), replace `v-model="enabled"` with `v-model="summary"` on the switch. Check should return `RV9001` with `v-model requires a writable Bool field: summary`. The getter returns display text. Restore the boolean field and inspect the derived text separately. The command below tests the correction on a disposable copy, including an increment of three and doubling the displayed value.

```sh
python tools/m31_trials.py target/debug/ruvue
```

On Windows pass `target/debug/ruvue.exe`. If the command fails before a scenario starts, check the path and native toolchain first. If the view remains unchanged after a save, read the watch diagnostic before restarting.
