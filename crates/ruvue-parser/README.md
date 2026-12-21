# Ruvue Parser

A dependency-free outer-block parser for Ruvue single-file components.
The parser extracts a required template, an optional script and any number of style blocks in source
order, borrowing their raw attributes and contents from the source.
It does not execute scripts or parse Vue expressions.

```rust
use ruvue_parser::parse;
let file = parse(r#"<template><window><text>Hello</text></window></template>
<style scoped>.title { color: red; }</style>"#).unwrap();
assert_eq!(file.template.body, "<window><text>Hello</text></window>");
assert_eq!(file.styles[0].attributes, "scoped");
assert!(file.script.is_none());
```

Use lowercase paired outer tags separated by whitespace. Nested templates
inside the outer template are supported. The Rust script scanner skips
quoted closing tags in Rust strings and comments. Other scripts and styles
end at the first literal matching closing tag. Errors report UTF-8 byte offsets.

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

[Component guide](https://github.com/zz-ai-creator/Ruvue/blob/main/docs/README.md)

## License

Licensed under the [MITNC-1.0 License](https://github.com/zz-ai-creator/Ruvue/blob/main/crates/ruvue-parser/LICENSE).
