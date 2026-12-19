# Components, events and lifetime

[简体中文](components.zh-CN.md) · [Docs](../README.md)

Start with [Entry.rv](../../examples/rust-tasks/Entry.rv) and its [parent](../../examples/rust-tasks/App.rv). Declare the child with `use crate::views::Entry;`. The parent provides a label, a writable model and a submit handler.

```vue
<Entry v-model="draft" :label="form.label" @submit="add">
  <template #heading><text>{{ form.label }}</text></template>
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
