# Ruvue

新组件使用 `.rv`，兼容 `.vue` 与旧版 `.ruvue`。参阅[原生 Rust 视图、组件与热更新](docs/native-views.zh-CN.md)，或运行 `ruvue run examples/rust-tasks/App.rv --watch`。

[English](README.md) · 简体中文

[M20 行为接口](docs/m20.zh-CN.md) · [M21 Rust 脚本和 Vue 模板](docs/m21.zh-CN.md) · [架构复审](docs/m21-review.zh-CN.md)

[M8 编译器与后端](docs/m8.zh-CN.md) · [M9 接入 Ruvis](docs/m9.zh-CN.md) · [M10 组件架构与后端采用](docs/m10.zh-CN.md) · [M11 Cargo 源码包](docs/m11.zh-CN.md) · [M12 Cargo 原生编译](docs/m12.zh-CN.md) · [M13 图片与资源加载](docs/m13.zh-CN.md) · [M14 构建缓存](docs/m14.zh-CN.md) · [M15 基础元素语义](docs/m15.zh-CN.md) · [M16 样式共享与层叠](docs/m16.zh-CN.md) · [M17 统一模块](docs/m17.zh-CN.md) · [M18 原生桥接](docs/m18.zh-CN.md) · [M19 原生渲染区域](docs/m19.zh-CN.md)

[工程目录与构建](docs/workspace.zh-CN.md) · [异步运行时](docs/m6.zh-CN.md)

[Ruvue 语言与组件](docs/language.zh-CN.md) · [CLI](docs/cli.zh-CN.md) · [CSS Lite](docs/css-lite.zh-CN.md) · [Design](docs/design.zh-CN.md)

使用 Cargo 直接运行[三层组件示例](docs/m12.zh-CN.md)。Cargo 自动解析 Ruvis 和默认脚本引擎 QuickJS。

```sh
cargo run --locked --manifest-path examples/source-packages/Cargo.toml -p sample-reader
```

可选 CLI 提供单文件预览。其独立宿主构建仍需相邻的 Ruvis 源码或 `RUVIS_PATH`。

```sh
cargo run --locked -p ruvue-cli --bin ruvue -- check crates/ruvue-backend-ruvis/examples/Components.rv
cargo run --locked -p ruvue-cli --bin ruvue -- run crates/ruvue-backend-ruvis/examples/Components.rv
```

## 解析器 API

直接使用 `ruvue-parser`。解析器借用原始文本，提取必需的 template 和可选的 script、style，顺序不限。

```rust
use ruvue_parser::parse;
let file = parse(r#"<template><window><text>Hello</text></window></template>
<style scoped>.title { color: red; }</style>"#).unwrap();
assert_eq!(file.template.body, "<window><text>Hello</text></window>");
assert_eq!(file.style.unwrap().attributes, "scoped");
assert!(file.script.is_none());
```

外层块使用小写成对标签，块之间只能出现空白字符。在唯一的外层模板内，Rust 组件可嵌套 `<template v-if>`、`<template v-for>` 和静态插槽模板。脚本和样式块遇到第一个匹配的结束标签即结束，包括字符串中的标签。错误位置使用 UTF-8 字节偏移。参阅 [Rust 组件模板复评](docs/rust-template-review.zh-CN.md)。

## 许可

Ruvue 采用 [MIT 许可证](LICENSE)。分发时保留版权和许可声明，无需在应用界面展示品牌标签。参阅[分发说明](docs/licensing.zh-CN.md)和[示例](examples/README.zh-CN.md)。
