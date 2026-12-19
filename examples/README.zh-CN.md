# 原生示例

[English](README.md) · [安装](../docs/guide/start.zh-CN.md) · [语法对照](../docs/reference/syntax.zh-CN.md)

[六库样式展示](css-gallery/README.md)提供独立运行的原生示例和 Chrome 视觉对照。

在仓库根目录运行。优先从 Rust 开始。对照脚本时复用同一个场景，显式选择 QuickJS 或 V8。

```sh
ruvue run examples/hello-world/Rust.rv --watch
ruvue test examples/events/Rust.rv --scenario examples/events/smoke.json
ruvue test examples/events/Events.rv --engine quickjs --scenario examples/events/smoke.json
```

| 任务 | Rust | 脚本对照 | 测试 |
|---|---|---|---|
| Forma Studio 矢量海报编辑器 | [App.rv](studio/App.rv) | Rust + Drawing | [JSON](studio/test.json) |
| Still 专注计时器 | [App.rv](focus/App.rv) | 纯 Rust | [JSON](focus/test.json) |
| 首次点击 | [Rust.rv](languages/Rust.rv) | [TypeScript.rv](languages/TypeScript.rv) | [JSON](languages/test.json) |
| 输入与重置 | [Rust.rv](hello-world/Rust.rv) | [App.rv](hello-world/App.rv) | [JSON](hello-world/smoke.json) |
| 开关和计算值 | [Rust.rv](counter/Rust.rv) | [Counter.rv](counter/Counter.rv) | [JSON](counter/smoke.json) |
| 两个输入框共享字段 | [Rust.rv](bindings/Rust.rv) | [Bindings.rv](bindings/Bindings.rv) | [JSON](bindings/smoke.json) |
| 子组件事件 | [Rust.rv](events/Rust.rv) | [Events.rv](events/Events.rv) | [JSON](events/smoke.json) |
| 组件插槽 | [Rust.rv](registry/Rust.rv) | [RegistryDemo.rv](registry/RegistryDemo.rv) | [JSON](registry/smoke.json) |
| 搜索与筛选 | [Rust.rv](people/Rust.rv) | [People.rv](people/People.rv) | [JSON](people/smoke.json) |
| 带键行重排 | [Rust.rv](layouts/Rust.rv) | [LayoutDemo.rv](layouts/LayoutDemo.rv) | [JSON](layouts/smoke.json) |
| 图片加载与错误 | [Rust.rv](images/Rust.rv) | [App.rv](images/App.rv) | [JSON](images/smoke.json) |

## 继续学习 Rust

[Counter](rust-counter/Counter.rv) · [Tags](rust-counter/Tags.rv) · [Tasks](rust-tasks/App.rv) · [Jobs](rust-jobs/App.rv) · [Cargo](rust-app) · [Workbench](rust-workbench)

## 专项示例

原有回归夹具保留对应脚本引擎。录制器覆盖计时器和 JS 导入，设置和排版验证脚本组件。原生桥接、位图、外部帧和纹理示例需要相应生产者或平台环境。

[Recorder](recorder/Recorder.rv) · [JS](recorder-js/Recorder.rv) · [Settings](settings/Settings.rv) · [Typography](typography) · [Bridge](native-bridge) · [Bitmap](bitmap) · [Surface](surface) · [Texture](texture) · [Packages](source-packages) · [CSS UI](../docs/compatibility/libraries.zh-CN.md)

[分发说明](../docs/licensing.zh-CN.md) · [MIT](../LICENSE)
