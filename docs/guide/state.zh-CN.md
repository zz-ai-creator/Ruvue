# Rust 组件状态

[English](state.md) · [文档](../README.zh-CN.md)

`ruvue new Desk` 默认使用 Rust。[标量 State](../../examples/rust-counter/Counter.rv) 可用类型别名和函数，[结构体](../../examples/rust-counter/Struct.rv) 可用字段和方法。`&self` 负责读取，`&mut self` 负责修改。可投影的标量包括 i32、bool、String、f32 和 f64。Rust 实现由 Cargo 检查。

运行[计数器示例](../../examples/languages/Rust.rv)，点击按钮后按空格，计数从 0 变为 2。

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

```sh
ruvue test examples/languages/Rust.rv --scenario examples/languages/test.json
```
