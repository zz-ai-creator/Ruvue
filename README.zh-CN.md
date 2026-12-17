# Ruvue

[English](README.md) · 简体中文

[M8 编译器与后端](docs/m8.zh-CN.md) · [M9 接入 Ruvis](docs/m9.zh-CN.md) · [M10 采用决策](docs/m10.zh-CN.md)

[工程目录与构建](docs/workspace.zh-CN.md) · [异步运行时](docs/m6.zh-CN.md)

[命令行工作流](docs/cli.zh-CN.md) · [原生 UI 契约与 Recorder 示例](docs/native-ui.zh-CN.md)

Ruvue 定义原生 UI 语义，用 Vue 风格的模板与脚本、CSS Lite 描述原生界面。新功能面向 [Ruvis](docs/m9.zh-CN.md)。通过 [`--backend ruvis`](docs/cli.zh-CN.md) 选择 Ruvis。标准 CLI 默认使用已冻结的 Slint 后端。[响应式与事件](docs/m7.zh-CN.md) 支持状态、计算属性、双向绑定、条件与列表、组件事件和动态样式。参见 [CSS Lite 布局与主题](docs/css-lite.zh-CN.md)。

按 [M7 执行模型](docs/m7.zh-CN.md) 静态编译 UI。用户脚本统一由工作线程上的 QuickJS 或 V8 执行。脚本默认使用 QuickJS，可通过 `--engine v8` 或 `runtime.engine` 切换。没有可执行脚本时生成纯原生应用。

- [静态编译契约](docs/static-v1.zh-CN.md)
- [M1.4 本地组件与插槽](docs/modules.zh-CN.md) · [设置窗口](examples/settings/Settings.ruvue)

- [设计原则与编译架构](docs/design.zh-CN.md)
- [单文件组件与语言规范草案](docs/language.zh-CN.md)
- [Slint → Ruvue 能力映射矩阵](docs/specification/slint-capabilities.zh-CN.md) · [Slint 编译样例](docs/specification/slint-probes.zh-CN.md)
- [组件注册与第三方 Slint 库](docs/component-registry.zh-CN.md) · [混合示例](examples/registry/RegistryDemo.ruvue)
- [M1 静态编译器与运行说明](docs/m1.zh-CN.md) · [Hello World](examples/hello-world/App.ruvue)

工作区由 `ruvue-parser` 提取源码块，`ruvue-backend-slint` 编译原生界面，`ruvue-cli` 提供命令行。

[事件示例](examples/events/Events.ruvue) · [属性绑定示例](examples/bindings/Bindings.ruvue)

[编译诊断与源码映射](docs/m1.zh-CN.md#编译诊断与源码映射)

## 运行第一个原生窗口

默认示例只需 Rust 工具链、目标平台构建工具及 Cargo 依赖。

```sh
cargo run --locked --bin ruvue -- run examples/hello-world/App.ruvue
cargo run --locked --bin ruvue -- run examples/layouts/LayoutDemo.ruvue
cargo run --locked --bin ruvue -- run examples/settings/Settings.ruvue
```

使用 `Window`、`Text`、`VerticalLayout` 等原名。编译器为 Button、CheckBox、LineEdit 等标准控件按需生成 std-widgets.slint 导入。

## 解析器 API

直接使用 `ruvue-parser`。解析器借用原始文本，提取必需的 template 和可选的 script、style，顺序不限。

```rust
use ruvue_parser::parse;
let file = parse(r#"<template><Window><Text>Hello</Text></Window></template>
<style scoped>.title { color: red; }</style>"#).unwrap();
assert_eq!(file.template.body, "<Window><Text>Hello</Text></Window>");
assert_eq!(file.style.unwrap().attributes, "scoped");
assert!(file.script.is_none());
```

使用小写成对标签，块之间只能出现空白字符。遇到第一个匹配的结束标签即结束当前块，包括字符串中的标签。不支持嵌套 template 和自闭合外层块。错误位置使用 UTF-8 字节偏移。

## 许可

本版可授权的 Ruvue 源码按自定义 [Ru Attribution License 1.0](LICENSE) 提供。可免费使用、修改、再分发、收费销售和闭源商用，无需支付版税或公开应用源码。保留版权及许可声明。对外分发使用本版构建界面的 GUI 软件时，请在关于页、启动画面、设置、技术致谢、官网或公开下载页之一清晰展示 `#Ruvue`。两项许可均适用时展示 `#Ruvue #Rufluent`。无需常驻水印。未对外分发的学习、内部开发和测试免展示。

既有 MIT 授权继续有效。Slint 和其他依赖有独立条款。参阅[许可与分发边界](docs/licensing.zh-CN.md)和[示例](examples/README.zh-CN.md)。
