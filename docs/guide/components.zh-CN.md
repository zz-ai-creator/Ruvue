# 组件、事件与生命周期

[English](components.md) · [文档](../README.zh-CN.md)

对照 [Entry.rv](../../examples/rust-tasks/Entry.rv) 和[父组件](../../examples/rust-tasks/App.rv)。通过 `use crate::views::Entry;` 引用子组件，父组件提供标签、可写模型和提交处理器。

```vue
<Entry v-model="draft" :label="form.label" @submit="add">
  <template #heading><text>{{ form.label }}</text></template>
  <text v-if="draft !== ''">Draft {{ draft }}</text>
</Entry>
```

`Props` 声明输入，`Models` 中的 `model_value` 将编辑器连接到父级。具名插槽提供标题，默认插槽显示草稿。返回 `Emit::Submit(title)` 向父级发送字符串。受控父级可拒绝变更，测试时分别检查请求事件和最终值。

视图同步后按子级优先调用 `mounted`。输入变化用 `props_changed`，清理用 `unmounted`。共享输入可用只读上下文，引用读取已提交的快照。可取消任务和计时器参见[任务示例](../../examples/rust-jobs/App.rv)。签名和组件包发现规则见[原生组件指南](../native-views.zh-CN.md)。

[Rust 与 TS 完整写法](../reference/syntax.zh-CN.md)
