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

给事件处理器标注类型时，使用 `import type { Event, EventTarget } from "ruvue/host"` 引入宿主接口。混合声明 `import { document, type EventTarget } from "ruvue/host"` 在运行时只绑定 `document`。类型导入的名称由 TypeScript 检查。派发示例见 [GlobalPhaseTS](../../tools/events/GlobalPhaseTS.rv)。

移除正在播放动画的子树时，树内的监听器仍可能收到动画取消事件。[DetachedPathTS](../../tools/events/DetachedPathTS.rv) 中的路径止于被移除的面板。仍连接文档的元素通常会经过 Document 和 Window。小写 `load` 在 Document 结束。自定义事件名区分大小写，`Load` 仍按普通路径传播。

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

## 同一交互的两种写法

| 需求 | Rust | JS / TS |
|---|---|---|
| 保存与派生状态 | `State` 字段和只读 getter | `ref` 和 `computed`，脚本中用 `.value` |
| 输入与双向绑定 | `Props`、`Models` | `defineProps`、`defineModel` |
| 通知父组件 | 返回 `Emit` 变体 | `defineEmits` 声明后调用 |
| 组件引用 | `&Refs` 读取已提交快照 | 通过 `defineExpose` 显式公开成员 |
| 清理资源 | `unmounted`、释放订阅句柄 | `onUnmounted`、解绑监听器 |
| 延迟与后台任务 | `Tasks` 管理实例任务 | `ruvue/timers` 定时，异步原生函数使用 `await` |

[组件示例](components.zh-CN.md)展示模型与提交事件。跨语言组合先核对 `rustView.scriptAdapter`，只传支持的值。表中的职责对应不意味着可以共享 VM 对象或活动事件。
