# 热更新与恢复

[English](reload.md) · [文档](../README.zh-CN.md)

```sh
ruvue run examples/rust-counter/Tags.rv --watch
ruvue preview examples/languages/TypeScript.rv --engine quickjs --watch
```

一次运行一条命令。首帧可操作后修改文字或作用域样式并保存。宿主兼容时，会应用新的视图文档，无需 Rust 编译、链接或替换进程。保留组件身份和键可保留状态，移除实例或变更身份可能重置状态。

修改支持的脚本 setup 会重新挂载受影响实例。根脚本变化重置根状态。更新被拒绝时旧视图仍可操作，修正诊断后再次保存。外部 I/O 与共享 VM 全局写入无法回滚。修改 Rust、原生依赖、组件注册表或切换引擎需要显式重启。普通 Cargo 运行没有监听器。

[测量方法与延迟](platforms.zh-CN.md) · [原生视图边界](../native-views.zh-CN.md)

## 四次保存实验

| watch 下的修改 | 验证结果 |
|---|---|
| 计数后修改 scoped 颜色 | 兼容宿主保留计数和进程。 |
| 破坏模板闭合标签 | 查看诊断，上一版仍可交互。恢复闭合标签再保存。 |
| 改 TS 或 JS setup 的初始值 | 受影响实例重新挂载，检查新初值。兼容的混合宿主保留未受影响的 Rust 状态。 |
| 修改 Rust 方法或原生依赖 | 停止后重新运行命令构建。 |

可试用 [JS 录制器](../../examples/recorder-js/Recorder.rv)和 [TS 父级与 Rust 子级](../../apps/cli/tests/fixtures/rust/mixed/App.rv)。混合入口先查 `rustView.scriptAdapter` 和 `rustView.mixedWatch`，再选 QuickJS 或 V8。纯 Rust 事件直接调用原生动作，无需 JS VM。
