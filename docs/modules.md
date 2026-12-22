# Unified modules and public interfaces

[Native Bridge](native-bridge.md)

[简体中文](modules.zh-CN.md) · [Resolution](stylesheets.md) · [Cargo](cargo-apps.md)

Within a package, import files relative to the declaring source or through its aliases. Across packages, address a direct Cargo dependency by its local name and request only public symbols. Directory structure is private. A public name does not grant access to its source file.

Keep CSS and asset exports explicit. Never evaluate an index to discover symbols. Native code runs with the privileges of the host. Import visibility is an API contract, not a sandbox.

## Public entry points

Opt in with a Cargo target and `[package.metadata.ruvue]`. An application can omit `entry` for `src/App.rv` when there is no root index. A library can omit `exports` for `src/index.ts`. Set both when a package supplies an app and a library. Retain the [Cargo library setup](cargo-apps.md) including a unique links value, the export build script and the generated imports include. A library containing Rust adapters compiles them with its own dependencies.

```toml
[package.metadata.ruvue]
modules = { options = "src/options.ts" }

[package.metadata.ruvue.styles]
"theme.css" = "src/theme.css"
```

```ts
// src/index.ts
export { default as Greeting } from "./Greeting.rv"
export { label } from "./labels.ts"
export { twice } from "base"
```

```ts
// src/options.ts
export { initial } from "./options.rs"
```

The static index accepts named re-exports and aliased default component exports. Component names start with an uppercase letter. Reject wildcard exports, duplicate names, initialization code and missing direct dependencies. Resolve each forwarding hop within its declaring package. A consumer can use `kit/options` but cannot reach `kit/src/options.rs` or import the private dependency `base`. Moving a file only changes the index. Explicit script paths publish the whole script module. Use named re-exports to publish a subset. Keep sensitive files outside packaged asset directories.

## Adapting an ordinary dependency

The [reader](../examples/source-packages/reader) calls an unmodified Rust dependency. Add it to the application and write the smallest adapter that the script needs.

```toml
[dependencies]
itoa = "1"
```

```rust
// src/format.rs
#[ruvue::export]
pub fn decimal(value: i32) -> String {
    itoa::Buffer::new().format(value).to_owned()
}
```

```vue
<script setup lang="ts">
import { Greeting as Message, twice, label } from "kit"
import { initial } from "kit/options"
import { decimal } from "./format.rs"
import "kit/theme.css"

const result = ref<string>(label(decimal(twice(initial()))))
</script>
<template>
    <window>
        <Message />
        <text>{{ result }}</text>
    </window>
</template>
```

The compiler consumes the marker in imported Rust source. Do not also declare that file with `mod`. Use concrete, safe, synchronous public free functions. Arguments and results support String, bool, i8/i16/i32, u8/u16/u32, f32/f64 and tuples. Return unit for undefined or Result with a displayable error for a JS exception. Use finite numbers. JSON carries arguments and results across the scalar host ABI. See [Native Bridge](native-bridge.md) for async functions, injected context and typed object handles. Adapt other references and generics to owned concrete types. Long calls block the script worker.

Only imported functions are registered before setup on the script worker. A native module selects a compiled host. Required shared mode rejects it. The CLI uses resolved direct dependency names and features for generated hosts. Use Cargo directly for custom registry, patch or target-specific dependency arrangements. Source modules are single files. Place multi-file Rust code in a normal Cargo library.

## Discovery and verification

```sh
cd examples/source-packages/reader
ruvue exports kit --json
ruvue check
ruvue test --engine quickjs
ruvue test --engine v8
cargo check --locked
```

The CLI lists public import spellings, props, events, script declarations where available, Rust signatures and public resource keys. It does not execute the index. Rust application checks compile the generated host. The scenario verifies the nested component and Result 42. Negative tests exercise same-file private functions, undeclared subpaths, duplicate names, script cycles and alias boundaries. Both engines must convert Result errors, handle tuples and observe edits to Rust source.
