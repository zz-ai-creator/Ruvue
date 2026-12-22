# 选择 Rust、TS 或 JS

[English](scripts.md) · [文档](../README.zh-CN.md)

`ruvue new Desk` 默认使用 Rust。[标量 State](../../examples/rust-counter/Counter.rv) 可用类型别名和函数，[结构体](../../examples/rust-counter/Struct.rv) 可用字段和方法。`&self` 负责读取，`&mut self` 负责修改。可投影的标量包括 i32、bool、String、f32 和 f64。Rust 实现由 Cargo 检查。

以下两份完整组件使用同一模板和[同一测试](../../examples/languages/test.json)。先点击按钮，再按空格，计数从 0 变为 2。

## Rust

```vue
<template>
  <window title="Counter" width="320px" height="180px">
    <button @click="add()">Count {{ count }}</button>
  </window>
</template>
<script lang="rust">
#[derive(Default)]
struct State {
    count: i32,
}

impl State {
    fn add(&mut self) {
        self.count += 1;
    }
}
</script>
```

## TypeScript

```vue
<template>
  <window title="Counter" width="320px" height="180px">
    <button @click="add">Count {{ count }}</button>
  </window>
</template>
<script setup lang="ts">
const count = ref(0)
function add(): void {
    count.value++
}
</script>
```

## 执行与选择

两份源码分别为 [Rust](../../examples/languages/Rust.rv) 和 [TypeScript](../../examples/languages/TypeScript.rv)。默认 Rust。使用 `ruvue new DeskTS --lang ts` 新建脚本工程。JS 使用 `--lang js`，将 TS 示例的脚本语言改为 `js` 并删除 `: void` 即可。

```sh
ruvue test examples/languages/Rust.rv --scenario examples/languages/test.json
ruvue test examples/languages/TypeScript.rv --scenario examples/languages/test.json --engine quickjs
```

QuickJS 和 V8 在工作线程执行脚本。纯 Rust 路径不创建这两种 VM。混合工程通过类型化组件接口通信，支持范围查看 `rustView.scriptAdapter`。平台操作保留在 Rust。[原生桥接](../native-bridge.zh-CN.md) · [热更新边界](reload.zh-CN.md)
