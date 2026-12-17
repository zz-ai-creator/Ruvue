# Ruvue Parser

A dependency-free outer-block parser for Ruvue single-file components.
This alpha extracts a required template and optional script and style in any
order, borrowing their raw attributes and contents from the source.
It does not execute scripts or parse Vue expressions.

```rust
use ruvue_parser::parse;
let file = parse(r#"<template><Window><Text>Hello</Text></Window></template>
<style scoped>.title { color: red; }</style>"#).unwrap();
assert_eq!(file.template.body, "<Window><Text>Hello</Text></Window>");
assert_eq!(file.style.unwrap().attributes, "scoped");
assert!(file.script.is_none());
```

Use lowercase paired tags. Only whitespace may separate blocks. Each block
ends at the first literal matching closing tag, including inside strings.
Nested template blocks and self-closing outer blocks are unsupported.
Offsets in errors are UTF-8 byte offsets.

## License

Licensed under the [MIT License](LICENSE).
