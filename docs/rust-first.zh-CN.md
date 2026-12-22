# Rust 组件与脚本宿主

[English](rust-first.md) · [工作区](workspace.zh-CN.md)

从[计数器](../examples/rust-counter/Counter.rv)看起。模板读取结构体字段和派生值，Rust 方法修改状态。纯 Rust 组件无需 JavaScript 虚拟机。使用预生成视图的 Cargo 工程先运行 `ruvue prepare`，修改源码后重新生成，再运行 Cargo。

## 哪些修改能保留状态

兼容的模板或样式修改可替换视图并保留运行状态。Rust 方法体编入宿主，修改后需要重新构建。按[热更新指南](guide/reload.zh-CN.md)核对宿主指纹，定位更新被拒绝的原因。

## 事件由谁处理

元素上的方法引用接收事件。无参动作写成 `@click="increment()"`。组件声明的事件将参数传给直接父组件。参见[事件接口与取消行为](reference/events.zh-CN.md)和[组件模型](guide/components.zh-CN.md)。

## 如何选择宿主

QuickJS 和 V8 在工作线程执行 JS 或可擦除类型的 TypeScript。混用组件前先查[能力清单](reference/capabilities.json)中的 `rustView.scriptAdapter`。跨组件可传递的值见 [Rust 视图](native-views.zh-CN.md)，异步命令见[宿主 API](guide/script-host.zh-CN.md)。状态变更后读取几何信息前，先确认具体接口的快照时序。
