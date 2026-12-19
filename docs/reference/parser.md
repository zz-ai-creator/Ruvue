# Current parser API

Use the dependency-free `ruvue-parser` crate to read component blocks.
This alpha extracts a required template and optional script and style in any
order, borrowing their raw attributes and contents from the source.
It does not execute scripts or parse Vue expressions.

```rust
use ruvue_parser::parse;
let file = parse(r#"<template><window><text>Hello</text></window></template>
<style scoped>.title { color: red; }</style>"#).unwrap();
assert_eq!(file.template.body, "<window><text>Hello</text></window>");
assert_eq!(file.style.unwrap().attributes, "scoped");
assert!(file.script.is_none());
```

Use lowercase paired outer tags with only whitespace between blocks.
Inside the single outer template, Rust views can group elements with
`<template v-if>`, `<template v-for>` and static slot templates.
Script and style blocks end at the first literal matching closing tag,
including inside strings. Errors use UTF-8 byte offsets.
