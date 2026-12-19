# 热更新与恢复

[English](reload.md) · [文档](../README.zh-CN.md)

```sh
ruvue run examples/rust-counter/Tags.rv --watch
ruvue preview examples/languages/TypeScript.rv --engine quickjs --watch
```

一次运行一条命令。首帧可操作后修改文字或作用域样式并保存。宿主兼容时，会应用新的视图文档，无需 Rust 编译、链接或替换进程。保留组件身份和键可保留状态，移除实例或变更身份可能重置状态。

修改支持的脚本 setup 会重新挂载受影响实例。根脚本变化重置根状态。更新被拒绝时旧视图仍可操作，修正诊断后再次保存。外部 I/O 与共享 VM 全局写入无法回滚。修改 Rust、原生依赖、组件注册表或切换引擎需要显式重启。普通 Cargo 运行没有监听器。

[测量方法与延迟](platforms.zh-CN.md) · [原生视图边界](../native-views.zh-CN.md)
