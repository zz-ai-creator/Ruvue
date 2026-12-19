# 解析器 API

`ruvue-parser` 借用源文本，提取一个模板、至多一个脚本及按源码顺序排列的零至多个样式块。它不执行脚本或验证表达式。

```rust
use ruvue_parser::parse;
let file = parse(r#"<template><window><text>Hello</text></window></template>
<style scoped>.title { color: red; }</style>"#).unwrap();
assert_eq!(file.template.body, "<window><text>Hello</text></window>");
assert_eq!(file.styles[0].attributes, "scoped");
assert!(file.script.is_none());
```

外层使用小写成对标签，块间仅允许空白。外层模板内可嵌套模板。Rust 脚本扫描会跳过字符串和注释中的结束标签，其他脚本和样式按首个匹配结束标签截断。错误位置以 UTF-8 字节计算。

```rust
use ruvue_parser::parse;
let file = parse("<style>a{}</style><template><template #title>Hi</template></template><style scoped>b{}</style>").unwrap();
assert_eq!(file.styles.len(), 2);
assert_eq!(file.styles[1].body, "b{}");
let source = "<style>中文</style>";
let error = parse(source).unwrap_err();
assert_eq!(error.offset, source.len());
assert_eq!(error.message, "missing template");
```
