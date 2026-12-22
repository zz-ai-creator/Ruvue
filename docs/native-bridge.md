# Native Bridge

[简体中文](native-bridge.zh-CN.md) · [Module resolution](modules.md)

The application lives in Ruvue components, scripts and styles. Cargo selects libraries. Rust adapters expose the smallest useful set of operations. Ruvue supplies a calling convention and a session lifetime. Window commands, networking, storage and other domain APIs stay with their original Rust libraries.

## First desktop call

Create the application with `ruvue new`. Keep its generated entry points. Import the adapter in the component. Use the host re-export `ruvue::ruvis` so the Rust window proxy and the commands share the exact same crate identity. No additional Ruvis dependency or build hook is necessary.

```rust
// src/window.rs
use ruvue::{Context, ruvis::desktop::WindowCommand};

#[ruvue::export]
pub fn rename(ctx: &Context, title: String) -> Result<(), String> {
    if ctx.window()?.command(WindowCommand::Title(title)) {
        Ok(())
    } else {
        Err("Window event loop closed".into())
    }
}
```

```vue
<script setup lang="ts">
import { rename } from "./window.rs"
const status = ref("Ready")
function apply() {
    try {
        rename("Document")
        status.value = "Queued"
    } catch (error) {
        status.value = error.message
    }
}
</script>
<template>
    <window title="Editor">
        <button @click="apply">Rename</button>
        <text>{{ status }}</text>
    </window>
</template>
```

The first parameter can be `&ruvue::Context` or an owned `ruvue::Context`. The compiler injects it. Public metadata lists only the parameters a script supplies, alongside context and asynchronous flags. Ordinary functions still work without a context. Import adapters by relative path or through [the public index](modules.md).

`ctx.window()?` returns a reference to the active Ruvis desktop Wake after first presentation. It fails during early setup, in a headless test and after session shutdown. Call from a user interaction. Command acceptance means queued. Verify a title change by reading the same system window before and after activation. Avoid a second copy of the renderer with incompatible Rust types.

## Task, event and handle lifetime

- A synchronous function runs on the JS worker. An exported Rust async function returns a JS Promise. Result errors become exceptions or rejections. Each outstanding native task gets a separate OS thread and a simple future executor. Libraries requiring an external reactor must provide it. Session shutdown cancels pending polls cooperatively. It cannot interrupt a blocking system call. Check `ctx.is_closed()` when doing long work.
- Import `{ on }` from `"ruvue/bridge"`. `const off = on("count", value => { count.value = value })` subscribes within one session. Call `off()` to detach. Component setup registers unmount cleanup. `ctx.emit("count", value)?` queues a JSON-serializable payload. Worker turns run listeners and Promise jobs before the next reactive flush. Offline settlement waits for tracked futures, not arbitrary threads.
- Return `ruvue::Handle::new(value)` from a function typed `ruvue::Handle<T>`. Pass the opaque object into another exported function taking that type. T must satisfy Send + Sync + 'static. Use interior mutability when needed. JS `item.dispose()` is idempotent. Already dispatched operations keep their own references. The session owns remaining objects until teardown. No finalizer timing guarantee.
- Per session, up to 32 outstanding tasks, 256 queued messages, 4096 objects and 1 MiB per event or task result. Excess work fails explicitly. Native code is trusted application code. The bridge supplies no file system, network or window command catalog.

## Try the complete example

The [counter](../examples/native-bridge/App.rv) and [adapter](../examples/native-bridge/adapter.rs) combine all five capabilities. The offline scenario checks the unavailable-window error and subsequent updates.

```sh
ruvue exports ruvue/bridge --json
ruvue check examples/native-bridge/App.rv
ruvue test examples/native-bridge/App.rv --scenario examples/native-bridge/smoke.json --engine quickjs
ruvue test examples/native-bridge/App.rv --scenario examples/native-bridge/smoke.json --engine v8
ruvue run examples/native-bridge/App.rv
```

## Windows V8 builds

When Cargo's registry sources and the target directory are on different drives, the V8 build script can request a directory symlink. If Windows denies that operation with error 1314, set CARGO_TARGET_DIR to a directory on the registry drive before running cargo build. The CLI's V8 target is listed by `ruvue cache info --json`. Check that it is on the correct drive. No changes to the application or its adapter are required.
