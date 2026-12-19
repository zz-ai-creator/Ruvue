# Templates and reactive values

[简体中文](templates.zh-CN.md) · [Docs](../README.md)

Use `.rv` for new work. Explicit `.vue` and legacy `.ruvue` paths remain valid. A component has one outer template, an optional script and optional styles. Use `window` at the app root. Child components return content.

```vue
<div v-for="(task, index) in tasks" :key="task.id">
  <text :class="{ done: task.done }">{{ index + 1 }}. {{ task.title }}</text>
  <button @click="toggle(task.id)">{{ task.done ? 'Undo' : 'Finish' }}</button>
</div>
```

In [Tasks](../../examples/rust-tasks/App.rv), the action mutates Rust state. The template projects values into text and attributes. Use a stable key that follows the task during reordering. Avoid an index as identity when items can move. Keep complex calculations in read-only Rust getters.

- `v-if`, `v-else-if`, `v-else` select mounted branches. `v-show` keeps a hidden instance.
- `v-text` or interpolation displays data. `v-bind` (`:`) reads attributes, `v-on` (`@`) calls actions, `v-model` writes a compatible field.
- `v-for` repeats keyed rows. `v-slot` (`#`) projects named content. Group branches or loops in an inner `template`.

Expressions use a checked subset. Try the [interactive counter](../../examples/rust-counter/Interactive.rv). Put separate controls beside explicit text leaves. For one sentence use `p` with `span`, `strong`, `b` and `br`. See [elements](../reference/elements.md).

[Full Rust and TS syntax](../reference/syntax.md)
