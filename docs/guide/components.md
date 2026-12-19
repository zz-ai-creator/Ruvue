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
