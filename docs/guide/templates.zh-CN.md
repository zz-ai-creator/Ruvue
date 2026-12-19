# 模板与响应式数据

[English](templates.md) · [文档](../README.zh-CN.md)

新文件使用 `.rv`，仍可显式引用 `.vue` 和旧版 `.ruvue`。组件使用一个外层模板，可选脚本和样式。应用根使用 `window`，子组件返回内容。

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
