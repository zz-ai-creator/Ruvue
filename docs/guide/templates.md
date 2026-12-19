# Templates and reactive values

[简体中文](templates.zh-CN.md) · [Docs](../README.md)

Use `.rv` for new work. Explicit `.vue` and legacy `.ruvue` paths remain valid. A component has one outer template, an optional script and optional styles. Use `window` at the app root. Child components return content.

## How state updates the view

Click **Increment**. The `@click` binding calls `increment`, which changes `count`. The template reads `{{ summary }}` to display the derived value. Turn on **Double**. The `v-model` binding writes `true` to `enabled`, `:class` adds the `on` class and `summary` updates. The stored count stays the same.

Runtime binding works without a watcher. CSS media queries respond to viewport changes, while [`--watch` hot reload](reload.md) applies compatible source edits. Test these three behaviors separately.

### One template, two scripts

These excerpts come from the [Rust](../../examples/counter/Rust.rv) and [TypeScript](../../examples/counter/Counter.rv) components. Pair the template with one script. The complete files also include scoped CSS.

```vue
<template>
  <window title="Counter" width="520px" height="240px" class="app">
    <div class="page">
      <text class="title">Counter</text>
      <text>{{ summary }}</text>
      <div class="row">
        <switch class="action" :class="{ on: enabled }" v-model="enabled" aria-label="Double"><text>Double</text></switch>
        <div class="action flexLayout" @click="increment" aria-label="Increment"><text>Increment</text></div>
      </div>
    </div>
  </window>
</template>
```

In Rust, read state with `&self` and change it in an action with `&mut self`. Bind the getter as `summary`. Calling `summary()` in the display expression is unsupported. Keep getters free of side effects and avoid relying on their evaluation count.

```vue
<script lang="rust">
#[derive(Default)]
struct State {
    count: i32,
    enabled: bool,
}

impl State {
    fn summary(&self) -> String {
        let value = if self.enabled { self.count.saturating_mul(2) } else { self.count };
        format!("Value: {value}")
    }

    fn increment(&mut self) {
        self.count = self.count.saturating_add(1);
    }
}
</script>
```

In TypeScript, use `ref` for mutable values and `computed` for derived values. Access refs through `.value` in the script and by name in the template.

```vue
<script setup lang="ts">
const count = ref(0)
const enabled = ref(false)
const history = []
const doubled = computed<number>(() => count.value * 2)
const summary = computed<string>(() => {
  const value = enabled.value ? doubled.value : count.value
  return `Value: ${value}`
})
function increment() {
  history.push(1)
  count.value = history.reduce((a, b) => a + b, 0)
}
</script>
```

### Verify the update

Run the [same scenario](../../examples/counter/smoke.json) from the repository root. Both implementations should display `Value: 0` → `Value: 1` → `Value: 2` → `Value: 4`. The final step checks that another increment still updates the derived value after the switch changes.

```sh
ruvue test examples/counter/Rust.rv --engine native --scenario examples/counter/smoke.json
ruvue test examples/counter/Counter.rv --engine quickjs --scenario examples/counter/smoke.json
ruvue test examples/counter/Counter.rv --engine v8 --scenario examples/counter/smoke.json
```

## Choosing a Rust template binding

| Intent | Syntax | Constraint |
|---|---|---|
| Display a derived value | `{{ summary }}` | A read-only getter cannot be a `v-model` target. |
| Bind an attribute | `:disabled="tasks.length === 0"` | Conditions require booleans. Avoid implicit truthiness. |
| Edit a value | `<input v-model="draft"/>` | Bind text to a writable string and switches to writable booleans. Declare writable component models in `Models`. `Props` are read-only. |
| Validate or reject input | `<input :value="draft" @input="edit($event)"/>` | `$event` carries the submitted value. Decide whether to commit it in the Rust action. |
| Invoke an action | `@click="toggle(task.id)"` | Match declared argument types. Keep assignments, function calls and complex calculations in the script. |
| Read the first row | `v-if="tasks.length > 0"` | Read `tasks[0].title` inside the guarded branch to handle an empty list. |

Display expressions support fields, integer arithmetic, same-type comparisons, boolean short-circuiting, string concatenation and ternaries. Integer division truncates toward zero. Avoid arbitrary JS, optional chaining and nullish coalescing in interpolation. See the [Rust view contract](../native-views.md).

## List identity and conditional branches

Rust supports nested keyed loops. Keys must be stable integers or nonempty strings unique among siblings. Index keys and two-way edits of key fields are rejected. Child state follows keys on reorder. For nested repetition in JS/TS, extract a child component.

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

## Which expression runs where?

With the Rust host, `v-if`, `v-else-if` and `v-else` choose one branch. Keep the chain adjacent. Use `v-show` when local state should survive hiding. Use `v-for` with `:key="task.id"` for reorderable rows. Inside a nested loop choose a key unique within its own siblings. `v-slot` passes content to an outlet. `v-text` reads display text, `v-bind` reads a property, `v-on` invokes an action and `v-model` requires a compatible writable target.

A getter derives a value when the view reads it. Do not rely on a particular evaluation count or perform I/O there. Test the committed view after the action. Editing CSS during watch exercises document replacement, while changing window width exercises layout. Neither checks a model write. Try the [write failure](workflow.md).
