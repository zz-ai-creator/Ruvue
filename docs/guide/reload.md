# Live updates and recovery

[简体中文](reload.zh-CN.md) · [Docs](../README.md)

```sh
ruvue run examples/rust-counter/Tags.rv --watch
ruvue preview examples/languages/TypeScript.rv --engine quickjs --watch
```

Run one command at a time. Wait for the first interactive frame. Change a label or a scoped CSS rule, then save. A compatible host applies a new view document without Rust compilation, linking or replacement. A stable component identity and key retain state. Removing an instance or changing its identity can reset it.

Changing a supported script setup remounts affected instances. A root setup edit resets root state. A rejected update leaves the old view usable. Fix the diagnostic and save again. External I/O and shared VM globals cannot be rolled back. A Rust edit, a new native dependency, registry changes or an engine change require an explicit restart. Ordinary Cargo execution has no watcher.

[Method and measured latency](platforms.md) · [Supported native views](../native-views.md)
