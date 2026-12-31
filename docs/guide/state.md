# Rust component state

[简体中文](state.zh-CN.md) · [Docs](../README.md)

`ruvue new Desk` starts in Rust. A [scalar State](../../examples/rust-counter/Counter.rv) needs only an alias and functions. A [struct](../../examples/rust-counter/Struct.rv) exposes fields and methods. Read through `&self` and update through `&mut self`. Supported scalar projections include i32, bool, String, f32 and f64. Cargo checks the Rust implementation.

Run the [counter](../../examples/languages/Rust.rv), click the button and press Space. The count changes from 0 to 2.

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
