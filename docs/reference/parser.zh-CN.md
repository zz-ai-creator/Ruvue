# 解析器 API

直接使用 `ruvue-parser`。解析器借用原始文本，提取必需的 template 和可选的 script、style，顺序不限。

```rust
use ruvue_parser::parse;
let file = parse(r#"<template><window><text>Hello</text></window></template>
<style scoped>.title { color: red; }</style>"#).unwrap();
assert_eq!(file.template.body, "<window><text>Hello</text></window>");
assert_eq!(file.style.unwrap().attributes, "scoped");
assert!(file.script.is_none());
```

外层块使用小写成对标签，块之间只能出现空白字符。在唯一的外层模板内，Rust 组件可嵌套 `<template v-if>`、`<template v-for>` 和静态插槽模板。脚本和样式块遇到第一个匹配的结束标签即结束，包括字符串中的标签。错误位置使用 UTF-8 字节偏移。参阅 [Rust 组件模板复评](../rust-template-review.zh-CN.md)。
