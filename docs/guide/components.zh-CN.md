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

## 追踪一次跨组件编辑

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

1. 输入 Alpha 通过 `Models.model_value` 回写父级 `draft`。`Props.label` 只提供可访问名称。默认插槽读取父级草稿。
2. Add 调用 `submit(model_value)`，`Emit::Submit(String)` 对应父级 `add` 动作。检查首行和清空后的草稿。
3. 需要校验时显式绑定 `:model-value` 和 `@update:modelValue`，记录请求值。拒绝时保持父字段不变，检查编辑器恢复到已提交值。直接绑定的观察回调在写入后执行。
4. 保留子实例并修改输入可观察 `props_changed`，移除实例可观察 `unmounted`。使用任务句柄取消未完成工作，解除外部订阅。参阅[异步任务](../../examples/rust-jobs/App.rv)和 [TS 组件对照](../reference/syntax.zh-CN.md)。
