# 组件、事件与生命周期

[English](components.md) · [文档](../README.zh-CN.md)

对照 [Entry.rv](../../examples/rust-tasks/Entry.rv) 和[父组件](../../examples/rust-tasks/App.rv)。通过 `use crate::views::Entry;` 引用子组件，父组件提供标签、可写模型和提交处理器。

```vue
<Entry v-model="draft" :label="form.label" @submit="add">
  <template #heading><text class="title">{{ form.label }} ({{ tasks.length }})</text></template>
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

## 跨包组件的公开契约

在 Rust 的 `Props` 和 `Models` 中，用原始标识符声明与关键字同名的字段。例如，`r#type: Option<String>` 在 Rust 中通过 `props.r#type` 读取，调用方写 `<Choice type="radio"/>`。模板和组件清单中的属性名都是 `type`。

[调用方](../../tools/m37/App.rv)通过 Cargo 依赖导入[库组件](../../tools/m37/Panel.rv)。两边都声明了 `count`。具名插槽和默认插槽读调用方的值，省略标题时，回退内容读库实例自己的值。

- 声明为 `Props` 的 `label` 由组件消费。外部 `class` 与单根节点原有类并存。示例中父级样式设定宽度，子级样式保留纵向排列和间距。父级的内联高度 120px 覆盖子级内联高度 100px，未传入时保留 100px。
- 调用处的 `aria-label` 覆盖根节点同名属性。未指定时，另一个实例保留库提供的名称。
- 一次 `Changed` 只更新对应父级一次。`v-if` 卸载后引用变为 `None`，重挂从初始值开始。兄弟实例和父级状态保留。

运行 `python tools/check-rust-library.py target/debug/ruvue.exe --composition` 验证两个 Rust 包和插槽错误位置。

## Rust 作用域插槽监听

[插槽出口](../../tools/events/ScopedTrigger.rv)可以提供具名属性和监听器。[调用方](../../tools/events/ScopedHost.rv)通过 `<template #default="trigger"><TriggerButton v-bind="trigger">Save</TriggerButton></template>` 显式绑定。直接传入未绑定的按钮时，它不会收到出口监听。

使用单根元素和一个参数。声明的属性从提供方的字段或 getter 读取。原生监听和未声明的 DOM 属性传给实际根元素。子内容和本地监听仍由调用方负责。写作 `v-bind="trigger" @focus="enter()"` 时，提供方的焦点监听先执行。调换两者位置也会调换执行顺序。参见[顺序用例](../../tools/events/ScopedOrder.rv)。

## 在 Rust 行事件中读取点击修饰键

[完整样例](../../tools/m35/Modifiers.rv)在同一次点击中读取当前行 ID 和触发该次操作的键盘状态。四个字段都是布尔值。按处理器签名选取需要的字段并决定顺序。普通 `@click="select(item.id)"` 继续可用。此扩展需要 Ruvis `activation-modifiers=1`，旧渲染器挂载时会报告缺失能力。场景可写 `{"click":{"label":"Second","ctrl":true}}`，未指定的修饰键默认关闭。

```vue
<div role="button" tabindex="0" :aria-label="item.name" v-for="item in rows" :key="item.slot"
     @click="select(item.id, $event.shiftKey, $event.ctrlKey, $event.altKey, $event.metaKey)">
  <text>{{ item.name }}</text>
</div>
```

## 组件根和只读插槽数据

已声明的输入、模型和事件优先。单根组件可透传未声明的 `id`、`aria-*`、静态 `title` 和 `data-*`。后两者保留为模板元数据，动态 `data-*` 用于已有 CSS 等值选择器。不要依赖实时 DOM 属性读取。

[输入示例](../../tools/events/CancelRootTS.rv) 在组件调用处使用 `@beforeinput.prevent.once`。派发时同步取消第一次编辑，第二次编辑正常触发 `input`。异步脚本回调无法追溯取消默认行为。父子组件可各自注册同一按键监听器。

[行提供方](../../tools/events/Records.rv) 在有键循环内输出 `<slot name="cell" :row="person" column="Name"/>`。[Rust](../../tools/events/RecordCells.rv)、[JS](../../tools/events/RecordCellsJS.rv) 和 [TS](../../tools/events/RecordCellsTS.rv) 调用方使用 `<template #cell="{ row, column: label }">`。其中 `row.name` 取当前行，`label` 取列名，`mark` 仍来自调用方。

支持字符串字面量、行字段、索引和直接传入的标量属性。别名只在投影内容中生效，不能用作模型写入目标。不支持嵌套解构、默认值、剩余参数或直接捕获提供方私有状态。脚本使用类型化组件路径，遵循混合组件的标量限制。监听器集合仍使用单参数加 `v-bind`。
