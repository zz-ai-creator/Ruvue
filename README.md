# Ruvue

English · [Chinese (Simplified)](README.zh-CN.md)

[M8 compiler boundary](docs/m8.md) · [M9 Ruvis integration](docs/m9.md) · [M10 component architecture and adoption](docs/m10.md)

[Workspace layout and builds](docs/workspace.md) · [Asynchronous runtime](docs/m6.md)

[Ruvue language and components](docs/language.md) · [CLI](docs/cli.md) · [CSS Lite](docs/css-lite.md) · [Design](docs/design.md)

Ruvis is the only UI backend. Install Rust and check out [Ruvis](https://github.com/zz-ai-creator/Ruvis) alongside Ruvue or point `RUVIS_PATH` to its source directory. Scripted views use QuickJS by default.

```sh
cargo run --locked -p ruvue-cli --bin ruvue -- check crates/ruvue-backend-ruvis/examples/Components.ruvue
cargo run --locked -p ruvue-cli --bin ruvue -- run crates/ruvue-backend-ruvis/examples/Components.ruvue
```

## Current parser API

Use the dependency-free `ruvue-parser` crate to read component blocks.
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

Covered source in this edition is available under the custom [Ru Attribution License 1.0](LICENSE). Free use, modification, redistribution, paid sales and closed-source commercial use are allowed without royalties or disclosure of application source. Retain copyright and license notices. Externally distributed GUIs built with this edition must clearly display `#Ruvue` in About, a splash screen, settings, technical credits, the official website or a public download page. Show `#Ruvue #Rufluent` when both apply. No permanent watermark is required. Personal study, internal development and tests without external distribution are exempt from display.

Earlier MIT grants remain valid. Third-party dependencies have separate terms. See [licensing and distribution](docs/licensing.md) and the [examples](examples/README.md).
