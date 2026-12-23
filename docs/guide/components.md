# Components, events and lifetime

[简体中文](components.zh-CN.md) · [Docs](../README.md)

Start with [Entry.rv](../../examples/rust-tasks/Entry.rv) and its [parent](../../examples/rust-tasks/App.rv). Declare the child with `use crate::views::Entry;`. The parent provides a label, a writable model and a submit handler.

```vue
<Entry v-model="draft" :label="form.label" @submit="add">
  <template #heading><text class="title">{{ form.label }} ({{ tasks.length }})</text></template>
  <text v-if="draft !== ''">Draft {{ draft }}</text>
</Entry>
```

`Props` supplies inputs. `Models.model_value` connects the child editor to the parent. The named slot provides the heading and the default slot shows the draft. Returning `Emit::Submit(title)` sends a String to the parent. A controlled parent can reject a requested change. Check the committed value separately from the emitted event.

After synchronization, `mounted` runs child first. Use `props_changed` for changed inputs and `unmounted` for cleanup. Use read-only context for shared inputs and references for committed snapshots. For cancellable work and timers try [Rust jobs](../../examples/rust-jobs/App.rv). See [native components](../native-views.md) for lifecycle signatures and package discovery.

[Full Rust and TS syntax](../reference/syntax.md)

## Follow one edit across the component boundary

```vue
<template>
  <div class="entry">
    <slot name="heading" />
    <input placeholder="Task title" v-model="model_value" :aria-label="label" />
    <slot />
    <button :disabled="model_value === ''" @click="submit(model_value)">Add</button>
  </div>
</template>

<script lang="rust">
struct Props {
    label: String,
}

struct Models {
    model_value: String,
}

enum Emit {
    Submit(String),
}

fn submit(title: String) -> Emit {
    Emit::Submit(title)
}
</script>
```

1. Typing Alpha writes `Models.model_value` through the parent binding to `draft`. `Props.label` only supplies the accessible name. The default slot reads the parent draft.
2. Add calls `submit(model_value)`. Match `Emit::Submit(String)` with the parent action `add`. Verify the first row and the cleared draft.
3. For validation, bind `:model-value` and handle `@update:modelValue` explicitly. Record the proposed value. If rejected, leave the parent field unchanged and assert the editor returns to the committed value. A direct binding observer runs after the write.
4. Change an input without removing the child to exercise `props_changed`. Remove it to exercise `unmounted`. Cancel pending work with the task handle and release external subscriptions. See [jobs](../../examples/rust-jobs/App.rv) and the [TS component examples](../reference/syntax.md).

## Cross-package component contract

Use raw identifiers for Rust keywords in `Props` and `Models`. For example, declare `r#type: Option<String>`, read `props.r#type` in Rust, and pass `<Choice type="radio"/>` in the calling template. The template and component manifest both use `type`.

The [caller](../../tools/m37/App.rv) imports a [library component](../../tools/m37/Panel.rv) through Cargo. Both declare `count`. Named and default slot content reads the caller's value. Omitting the title renders fallback content using the library instance's value.

- The child consumes `label` through `Props`. The caller's class joins the existing class on the single root. Here the parent stylesheet sets width while the child keeps its column layout and gap. The caller’s inline height of 120px overrides the child's inline 100px. The second instance keeps 100px.
- The caller's `aria-label` overrides the root attribute. The second instance keeps the library name.
- One `Changed` reaches its parent once. Removing the instance with `v-if` clears its reference to `None`. Remounting resets its state while the sibling and parent retain theirs.

Run `python tools/check-rust-library.py target/debug/ruvue.exe --composition` to exercise both Rust packages and check the slot diagnostic location.

## Rust scoped slot listeners

A [slot outlet](../../tools/events/ScopedTrigger.rv) can offer named attributes and event listeners. The [caller](../../tools/events/ScopedHost.rv) opts in with `<template #default="trigger"><TriggerButton v-bind="trigger">Save</TriggerButton></template>`. A plain child without that binding receives none of the outlet listeners.

Use one root and one parameter. An outlet binding to a declared prop reads a field or getter on the provider. Native listeners and undeclared DOM attributes reach the concrete root. The caller still owns its children and local handlers. With `v-bind="trigger" @focus="enter()"`, the provided focus listener runs before the caller's listener. Reversing the attributes reverses their order. See the [order test](../../tools/events/ScopedOrder.rv).

## Click modifiers in Rust row handlers

The [complete example](../../tools/m35/Modifiers.rv) reads the current row ID together with modifiers from the activating input edge. Pass any of the four boolean fields in the order required by the handler. Plain `@click="select(item.id)"` still works. This extension requires Ruvis `activation-modifiers=1`. Older renderers report the missing capability at mount. Use `{"click":{"label":"Second","ctrl":true}}` in scenarios. Omitted modifiers default to false.

```vue
<div role="button" tabindex="0" :aria-label="item.name" v-for="item in rows" :key="item.slot"
     @click="select(item.id, $event.shiftKey, $event.ctrlKey, $event.altKey, $event.metaKey)">
  <text>{{ item.name }}</text>
</div>
```

## Component roots and read-only slot data

Declared inputs, models and events take priority. A single root can inherit undeclared `id`, `aria-*`, static `title` and `data-*`. The latter two are template metadata. Dynamic `data-*` serves existing CSS equality selectors. Do not rely on live DOM attribute reads.

The [input example](../../tools/events/CancelRootTS.rv) uses `@beforeinput.prevent.once` on the component. Dispatch cancels the first edit synchronously. The second edit fires `input`. An asynchronous script callback cannot retroactively cancel the default action. Parent and child can each register a listener for the same key.

The [row provider](../../tools/events/Records.rv) renders `<slot name="cell" :row="person" column="Name"/>` in a keyed loop. [Rust](../../tools/events/RecordCells.rv), [JS](../../tools/events/RecordCellsJS.rv) and [TS](../../tools/events/RecordCellsTS.rv) callers use `<template #cell="{ row, column: label }">`. The current row supplies `row.name`, the column supplies `label` and the caller still owns `mark`.

Supported values include string literals, row fields, indices and directly supplied scalar props. Aliases are read-only and scoped to the projected content. Nested patterns, defaults, rest parameters and direct capture of private provider state are unsupported. Script callers use typed component lowering with the scalar limits of mixed components. Listener bundles still use one parameter with `v-bind`.
