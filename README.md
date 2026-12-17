# Ruvue

English · [Chinese (Simplified)](README.zh-CN.md)

[M8 compiler boundary](docs/m8.md) · [M9 Ruvis integration](docs/m9.md) · [M10 adoption criteria](docs/m10.md)

[Workspace layout and builds](docs/workspace.md) · [Asynchronous runtime](docs/m6.md)

[CLI workflow](docs/cli.md) · [Native UI contracts and Recorder example](docs/native-ui.md)

Ruvue compiles Vue-style components and CSS Lite into a typed UI representation. New features target [Ruvis](docs/m9.md). Select Ruvis with [`--backend ruvis`](docs/cli.md). The standard CLI defaults to the frozen Slint backend.

## Run a window

Install stable Rust and the platform linker. Run these commands at the repository root.

```sh
cargo run --locked --bin ruvue -- check examples/settings/Settings.ruvue
cargo run --locked --bin ruvue -- run examples/hello-world/App.ruvue
cargo run --locked --bin ruvue -- run examples/layouts/LayoutDemo.ruvue
cargo run --locked --bin ruvue -- run examples/settings/Settings.ruvue
cargo run --locked --bin ruvue -- run examples/bindings/Bindings.ruvue
cargo run --locked --bin ruvue -- run examples/events/Events.ruvue
```

Slint built-ins and standard widgets are available by default. [Register optional libraries](docs/component-registry.md) to use third-party components.

## Project guide

- [Diagnostics and source maps](docs/m1.md#diagnostics-and-source-maps)
- [Compiler and CLI](docs/m1.md) · [Local components and slots](docs/modules.md) · [CSS Lite](docs/css-lite.md)
- [Design and static compilation boundary](docs/design.md) · [Language specification](docs/language.md)
- [Slint capability matrix](docs/specification/slint-capabilities.md) · [Slint probes](docs/specification/slint-probes.md)
- [Static contract](docs/static-v1.md) · [Verification](docs/workspace.md)

The [M7 execution model](docs/m7.md) compiles UI to Slint and runs all user scripts on a worker. QuickJS is the default for scripts. Select V8 with `--engine v8` or `runtime.engine`. Script-free applications use a native host.

## Current parser API

Use the dependency-free `ruvue-parser` crate to read component blocks.
This alpha extracts a required template and optional script and style in any
order, borrowing their raw attributes and contents from the source.
It does not compile Slint, execute scripts or parse Vue expressions.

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

Earlier MIT grants remain valid. Slint and other dependencies have separate terms. See [licensing and distribution](docs/licensing.md) and the [examples](examples/README.md).
