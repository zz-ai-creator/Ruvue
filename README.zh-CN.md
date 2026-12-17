# Ruvue

[English](README.md) · 简体中文

[M8 编译器与后端](docs/m8.zh-CN.md) · [M9 接入 Ruvis](docs/m9.zh-CN.md) · [M10 组件架构与后端采用](docs/m10.zh-CN.md)

[工程目录与构建](docs/workspace.zh-CN.md) · [异步运行时](docs/m6.zh-CN.md)

[Ruvue 语言与组件](docs/language.zh-CN.md) · [CLI](docs/cli.zh-CN.md) · [CSS Lite](docs/css-lite.zh-CN.md) · [Design](docs/design.zh-CN.md)

新项目面向 Ruvis。构建原生窗口需要 Rust 工具链和 Ruvis 开发版源码。通过 RUVIS_PATH 指定源码目录。标准 CLI 仍默认选择已冻结的 Slint 后端。

```sh
cargo run --locked -p ruvue-cli --no-default-features --bin ruvue -- check crates/ruvue-backend-ruvis/examples/Components.ruvue --backend ruvis
cargo run --locked -p ruvue-cli --no-default-features --bin ruvue -- run crates/ruvue-backend-ruvis/examples/Components.ruvue --backend ruvis
```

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
