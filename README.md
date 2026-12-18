# Ruvue

Use `.rv` for new components. Existing `.vue` and `.ruvue` files remain supported. See [Native Rust views, components and live updates](docs/native-views.md) or run `ruvue run examples/rust-tasks/App.rv --watch`.

English · [Chinese (Simplified)](README.zh-CN.md)

[M20 Behavior API](docs/m20.md) · [M21 Rust scripts and Vue templates](docs/m21.md) · [Architecture review](docs/m21-review.md)

[M8 compiler boundary](docs/m8.md) · [M9 Ruvis integration](docs/m9.md) · [M10 component architecture and adoption](docs/m10.md) · [M11 Cargo source packages](docs/m11.md) · [M12 Cargo native builds](docs/m12.md) · [M13 Images](docs/m13.md) · [M14 Build cache](docs/m14.md) · [M15 Element semantics](docs/m15.md) · [M16 CSS sharing and cascade](docs/m16.md) · [M17 Unified modules](docs/m17.md) · [M18 Native Bridge](docs/m18.md) · [M19 Native surfaces](docs/m19.md)

[Workspace layout and builds](docs/workspace.md) · [Asynchronous runtime](docs/m6.md)

[Ruvue language and components](docs/language.md) · [CLI](docs/cli.md) · [CSS Lite](docs/css-lite.md) · [Design](docs/design.md)

Run the [three-package application](docs/m12.md) with Cargo. Cargo resolves Ruvis and the default QuickJS engine.

```sh
cargo run --locked --manifest-path examples/source-packages/Cargo.toml -p sample-reader
```

The optional CLI supports standalone files. Its preview host still needs a sibling Ruvis checkout or `RUVIS_PATH`.

```sh
cargo run --locked -p ruvue-cli --bin ruvue -- check crates/ruvue-backend-ruvis/examples/Components.rv
cargo run --locked -p ruvue-cli --bin ruvue -- run crates/ruvue-backend-ruvis/examples/Components.rv
```

## Current parser API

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

## License

Ruvue is available under the [MIT License](LICENSE). Keep the copyright and license notice with copies or substantial portions. No visible branding is required. See the [distribution guide](docs/licensing.md) and [examples](examples/README.md).
