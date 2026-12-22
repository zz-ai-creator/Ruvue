# Ruvue 文档

[English](README.md) · [首页](../README.zh-CN.md) · [示例](../examples/README.zh-CN.md) · [JSON](reference/capabilities.json) · [脚本宿主 API](guide/script-host.zh-CN.md)

初次使用时，先运行计数器并修改 CSS，再跟随任务列表示例了解输入和事件流。通用示例优先使用 Rust，语法对照页同时给出 Rust 和 TypeScript 写法。

**以当前检出版本为准。** 先走一遍[应用实操](guide/workflow.zh-CN.md)。生成代码前核对同版本 CLI、能力 JSON 和运行场景。

## 入门

- [安装 CLI 或接入 Cargo](guide/install.zh-CN.md)
- [运行仓库示例](guide/start.zh-CN.md)
- [VS Code 设计预览](guide/vscode.zh-CN.md)
- [脚本选择](guide/scripts.zh-CN.md)
- [Rust 和 TS 语法对照](reference/syntax.zh-CN.md)

## 开发应用

- [模板、状态与列表](guide/templates.zh-CN.md)
- [组件、插槽、事件和生命周期](guide/components.zh-CN.md)
- [热更新与恢复](guide/reload.zh-CN.md)
- [原生绘图与外部帧](guide/graphics.zh-CN.md)
- [自动化场景与无障碍](guide/testing.zh-CN.md)
- [解析器 API](reference/parser.zh-CN.md)
- [CLI 与 AI 工作流](guide/tooling.zh-CN.md)
- [平台与性能实测](guide/platforms.zh-CN.md)

## 查询能力

- [Web API 与原生扩展](script-api.zh-CN.md) · [宿主操作示例](guide/script-host.zh-CN.md)
- [兼容性与常见问题](guide/tooling.zh-CN.md#兼容性与常见问题) · [改动与重载](guide/reload.zh-CN.md#保存后会发生什么)

- [DOM 事件、默认行为与组件通信](reference/events.zh-CN.md)
- [元素契约](reference/elements.zh-CN.md)
- [CSS 声明矩阵](reference/css.zh-CN.md)
- [六库与 Chrome 对照](compatibility/libraries.zh-CN.md)
- [Rust 组件 API](native-views.zh-CN.md)
- [语言与脚本契约](language.zh-CN.md)
- [CSS 取值和限制](css-scope.zh-CN.md)
- [CLI 手册](cli.zh-CN.md)
- [测试协议](automation.zh-CN.md)

## 工程与原生集成

- [Cargo 应用](cargo-apps.zh-CN.md) · [源码包](source-packages.zh-CN.md) · [公开模块](modules.zh-CN.md)
- [共享样式与层叠](stylesheets.zh-CN.md) · [图片加载](images.zh-CN.md)
- [原生桥接](native-bridge.zh-CN.md) · [外部帧](surface.zh-CN.md) · [GPU 纹理](texture.zh-CN.md)

## 工程维护

- [模块与标准所有权](architecture/ownership.zh-CN.md) · [并行开发与合入](architecture/integration.zh-CN.md)
- [Web API 契约](web-api-standard.zh-CN.md) · [事件规则](events-standard.zh-CN.md)
- [运行架构](rust-first.zh-CN.md) · [工作区](workspace.zh-CN.md) · [构建缓存](build-cache.zh-CN.md)
- [验证与 CI](verification.zh-CN.md) · [参考页维护](development/reference.zh-CN.md)
- [分发许可](licensing.zh-CN.md) · [文档索引](archive.zh-CN.md)
