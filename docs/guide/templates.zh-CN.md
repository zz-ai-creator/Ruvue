# 模板与响应式数据

[English](templates.md) · [文档](../README.zh-CN.md)

新文件使用 `.rv`，仍可显式引用 `.vue` 和旧版 `.ruvue`。组件使用一个外层模板，可选脚本和样式。应用根使用 `window`，子组件返回内容。

## 状态怎样改变界面

点击 **Increment** 时，`@click` 调用 `increment`，它修改 `count`。模板读取 `{{ summary }}` 显示派生值。打开 **Double** 时，`v-model` 将 `true` 写回 `enabled`，`:class` 使开关获得 `on` 类，`summary` 也随之更新。此时 `count` 本身没有翻倍。

这是运行时的数据绑定。缩窄窗口时由 CSS 媒体查询调整布局，编辑文件后由 [`--watch` 热更新](reload.zh-CN.md)替换兼容的视图。这三种变化可以分别验证，运行时绑定无需开启监听器。

### 同一模板，两种脚本

以下片段来自[纯 Rust](../../examples/counter/Rust.rv) 和 [TypeScript](../../examples/counter/Counter.rv) 组件。共用模板，脚本二选一。完整文件还包含作用域 CSS。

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

Rust 用 `&self` 读取状态、用 `&mut self` 执行动作。模板按名称读取 `summary`，不写 `summary()`。保持读取方法无副作用，避免依赖它的执行次数。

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

TypeScript 用 `ref` 保存可变值，用 `computed` 派生只读值。脚本内通过 `.value` 读写引用，模板直接使用名称。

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

### 如何验证

在仓库根目录运行[同一个场景](../../examples/counter/smoke.json)。两种实现都应依次显示 `Value: 0` → `Value: 1` → `Value: 2` → `Value: 4`。最后一步验证开关开启后，修改计数仍能更新派生结果。

```sh
ruvue test examples/counter/Rust.rv --engine native --scenario examples/counter/smoke.json
ruvue test examples/counter/Counter.rv --engine quickjs --scenario examples/counter/smoke.json
ruvue test examples/counter/Counter.rv --engine v8 --scenario examples/counter/smoke.json
```

## Rust 模板中如何选择绑定

| 需求 | 写法 | 注意事项 |
|---|---|---|
| 显示派生值 | `{{ summary }}` | 只读计算值不能作为 `v-model` 的写入目标。 |
| 读取属性 | `:disabled="tasks.length === 0"` | 条件需要布尔值。不要依赖数字或字符串自动转为真假。 |
| 双向编辑 | `<input v-model="draft"/>` | 文本绑定可写字符串，开关绑定可写布尔值。子组件用 `Models` 声明可写模型，`Props` 只读。 |
| 校验或拒绝输入 | `<input :value="draft" @input="edit($event)"/>` | `$event` 是提交的值。在 Rust 动作中决定是否写回。 |
| 执行动作 | `@click="toggle(task.id)"` | 调用已声明的动作，参数类型要匹配。把赋值、函数调用和复杂计算放入脚本。 |
| 访问第一行 | `v-if="tasks.length > 0"` | 在该分支中读取 `tasks[0].title`，避免空列表越界。 |

显示表达式支持字段、整数运算、同类型比较、布尔短路、字符串拼接与三元表达式。整数除法向零截断。不要在插值中写任意 JS、可选链或空值合并。详见 [Rust 视图契约](../native-views.zh-CN.md)。

## 列表身份与分支

Rust 支持嵌套带键循环。键使用同级唯一、稳定的整数或非空字符串，不能使用索引作键，也不能双向编辑键字段。重排后子组件状态随键移动。JS/TS 的嵌套重复请拆成子组件。

```vue
<div v-for="(task, index) in tasks" :key="task.id">
  <text :class="{ done: task.done }">{{ index + 1 }}. {{ task.title }}</text>
  <button @click="toggle(task.id)">{{ task.done ? 'Undo' : 'Finish' }}</button>
</div>
```

在[任务示例](../../examples/rust-tasks/App.rv)中，动作修改 Rust 状态，模板将值投影到文字和属性。重排时键应跟随任务，位置可变时避免用索引作身份。复杂计算放入 Rust 只读方法。

- `v-if`、`v-else-if`、`v-else` 决定挂载分支。`v-show` 隐藏时保留实例。
- `v-text` 或插值显示数据。`v-bind`（`:`）读取属性，`v-on`（`@`）调用动作，`v-model` 写入类型兼容的字段。
- `v-for` 重复带键的行。`v-slot`（`#`）投影具名内容。内部 `template` 可对分支或循环分组。

表达式有受检范围，参见[交互计数器](../../examples/rust-counter/Interactive.rv)。控件旁的文字需要独立文字节点。句内混排可用 `p` 配合 `span`、`strong`、`b` 和 `br`。参见[标签参考](../reference/elements.zh-CN.md)。

[Rust 与 TS 完整写法](../reference/syntax.zh-CN.md)

## 表达式在哪个阶段生效

Rust 宿主通过相邻的 `v-if`、`v-else-if`、`v-else` 选择一个分支。隐藏时要保留局部状态，用 `v-show`。可重排行用 `v-for` 和 `:key="task.id"`，嵌套循环的键在各自同级内唯一。`v-slot` 向插槽传递内容。`v-text` 读取显示文本，`v-bind` 读取属性，`v-on` 调用动作，`v-model` 需要类型兼容的可写目标。

视图读取派生值时调用 getter。不要依赖具体求值次数，也不要在其中执行 I/O。动作完成后验证提交到界面的值。watch 时修改 CSS 验证文档替换，改变窗口宽度验证布局，二者都无法验证模型回写。试试[写入失败示例](workflow.zh-CN.md)。
