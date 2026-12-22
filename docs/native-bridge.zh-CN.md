# 原生桥接

[English](native-bridge.md) · [统一模块](modules.zh-CN.md)

应用以 Ruvue 组件、脚本和样式为主。Cargo 管理依赖，Rust 文件只适配应用实际需要的方法。框架提供调用协议和会话生命周期，窗口、网络、存储等功能沿用原库 API。

## 首次调用窗口 API

使用 `ruvue new` 创建应用，保留自动生成的入口。组件直接导入适配文件。通过 `ruvue::ruvis` 使用宿主已链接的 Ruvis，确保原生类型来自同一个 crate 实例。无需再添加 Ruvis 依赖或修改构建脚本。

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

首个参数可写为 `&ruvue::Context` 或 `ruvue::Context`，由编译器注入。公开元数据只列出 JS 传入的参数，并标记是否需要上下文、是否异步。普通函数可以省略上下文。适配文件沿用相对导入及 [公开索引](modules.zh-CN.md)。

首帧呈现后，`ctx.window()?` 返回当前窗口的 Ruvis Wake 引用。在早期 setup、离屏运行及宿主关闭后调用会返回错误。建议在用户交互后调用。命令返回成功只表示已经入队，验收要读取同一系统窗口实际变化前后的标题。

## 任务、事件与对象生命周期

- 同步函数在 JS 工作线程执行。导出的 Rust async 函数对应 JS Promise，Result 错误转换为异常或拒绝。每项异步任务使用独立系统线程和简单的 Future 执行器。需要外部运行时的库须自行提供。会话关闭时协作取消等待中的 Future，阻塞系统调用无法强制中断。长任务可检查 `ctx.is_closed()`。
- 从 `"ruvue/bridge"` 导入 `{ on }`。通过 `const off = on("count", value => { count.value = value })` 订阅当前会话内的事件，调用 `off()` 退订。子组件卸载时自动清理。Rust 调用 `ctx.emit("count", value)?` 发送可 JSON 序列化的数据。事件和 Promise 回调回到脚本线程执行，触发响应式刷新。离屏测试等待桥接管理的异步任务，不跟踪任意外部线程。
- Rust 返回类型为 `ruvue::Handle<T>` 时，通过 `ruvue::Handle::new(value)` 创建句柄。JS 持有不透明对象，可传回相同类型的原生函数。T 必须满足 Send + Sync + 'static，修改状态可使用内部可变性。JS 调用 `item.dispose()` 释放，重复调用安全。已派发的任务保留自己的引用，会话关闭时释放剩余对象。
- 每个会话最多 32 项在途任务、256 条排队消息、4096 个对象。单个事件或异步结果上限为 1 MiB。原生代码拥有宿主权限。

## 运行示例

[计数器](../examples/native-bridge/App.rv) 和 [Rust 适配文件](../examples/native-bridge/adapter.rs) 组合了五项能力。离屏场景验证窗口不可用及后续更新。

```sh
ruvue exports ruvue/bridge --json
ruvue check examples/native-bridge/App.rv
ruvue test examples/native-bridge/App.rv --scenario examples/native-bridge/smoke.json --engine quickjs
ruvue test examples/native-bridge/App.rv --scenario examples/native-bridge/smoke.json --engine v8
ruvue run examples/native-bridge/App.rv
```

## Windows 上的 V8 构建

如果 Cargo 注册表源码和编译目标目录位于不同盘符，V8 构建脚本可能需要创建目录符号链接。Windows 拒绝并返回错误 1314 时，将 CARGO_TARGET_DIR 指向与注册表源码同盘的目录，再执行 cargo build。可用 `ruvue cache info --json` 查看 CLI 的 V8 目标目录并核对盘符。无需修改应用或适配文件。
