# Choosing Rust, TS or JS

[简体中文](scripts.zh-CN.md) · [Docs](../README.md)

`ruvue new Desk` starts in Rust. A [scalar State](../../examples/rust-counter/Counter.rv) needs only an alias and functions. A [struct](../../examples/rust-counter/Struct.rv) exposes fields and methods. Read through `&self` and update through `&mut self`. Supported scalar projections include i32, bool, String, f32 and f64. Cargo checks the Rust implementation.

These complete components share a template and [one scenario](../../examples/languages/test.json). Click the button and press Space to go from 0 to 2.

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

For a typed event handler, import the host interfaces with `import type { Event, EventTarget } from "ruvue/host"`. A mixed declaration such as `import { document, type EventTarget } from "ruvue/host"` binds only `document` at runtime. TypeScript checks the names of type-only imports. See [GlobalPhaseTS](../../tools/events/GlobalPhaseTS.rv) for a dispatch example.

When an animated subtree is removed, an animation cancellation can still reach listeners inside that subtree. In [DetachedPathTS](../../tools/events/DetachedPathTS.rv), the path ends at the removed panel. For a connected element, the path includes Document and usually Window. The lower-case event name `load` stops at Document. Custom event names are case-sensitive, so `Load` follows the ordinary route.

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

## Run both

Sources for [Rust](../../examples/languages/Rust.rv) and [TypeScript](../../examples/languages/TypeScript.rv). Rust is the default. Use `ruvue new DeskTS --lang ts` to create a script project. For JS choose `--lang js`, change the TS language attribute to `js` and omit `: void`.

```sh
ruvue test examples/languages/Rust.rv --scenario examples/languages/test.json
ruvue test examples/languages/TypeScript.rv --scenario examples/languages/test.json --engine quickjs
```

QuickJS and V8 run script behavior on a worker. Pure Rust creates neither VM. In mixed projects use typed component boundaries and check `rustView.scriptAdapter` for supported operations. Keep platform work in Rust. [Native bridge](../native-bridge.md) · [Reload boundaries](reload.md)

## The same interaction in two languages

| Need | Rust | JS / TS |
|---|---|---|
| Store and derive state | `State` fields and read-only getters | `ref` and `computed` with `.value` in scripts |
| Inputs and writable models | `Props` and `Models` | `defineProps` and `defineModel` |
| Notify the parent | Return an `Emit` variant | Declare with `defineEmits` and emit |
| Component references | Read committed snapshots through `&Refs` | Publish members explicitly with `defineExpose` |
| Cleanup | `unmounted` and subscription ownership | `onUnmounted` and listener removal |
| Delayed and background work | Instance-owned `Tasks` | `ruvue/timers` for delays and `await` for native async functions |

The [component example](components.md) connects a model and a submit event. Check `rustView.scriptAdapter` before crossing languages. Matching responsibilities do not imply shared VM objects or live event handles.
