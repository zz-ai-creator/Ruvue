# Cargo source packages

A Cargo package owns its UI source, public component surface and assets. Cargo resolves packages and builds Rust. Ruvue compiles reachable views. An application entry is independent of the exported components. Importing a library must never run its application.

[简体中文](source-packages.zh-CN.md) · [Metadata schema](ruvue.schema.json) · [CLI prerequisites](cli.md)

## Create a source package

```sh
ruvue new desk
cd desk
ruvue check --json
ruvue prepare
cargo run -- --smoke
ruvue test --json
```

New applications include a Rust binary, counter, assets and scenario. Run `ruvue prepare` before `cargo run`. For existing packages, `ruvue init` preserves Rust sources. Follow [Cargo integration](cargo-apps.md) to wire the host.

Cargo.toml is the only project manifest. Discovery starts at the explicit file or working directory. Use `--manifest-path PATH` to select a manifest. Standalone files still work. Move earlier JSON settings to the TOML table below and spell the optional backend checkout setting `ruvis-path`. Relative configuration paths start at the declaring manifest. The [schema](ruvue.schema.json) describes the metadata table alone. Run `ruvue schema` to print it.

```toml
[package.metadata.ruvue]
entry = "src/App.rv"
exports = "src/index.ts"
scenario = "smoke.json"

[package.metadata.ruvue.assets]
root = "assets"
mode = "embed"

[package.metadata.ruvue.alias]
"@views" = "src/views"

[package.metadata.ruvue.runtime]
engine = "quickjs"

[package.metadata.ruvue.renderer]
backend = "software"

[package.metadata.ruvue.tasks]
verify = ["cargo", "check", "--lib"]
```

Supply an entry or public exports through exports, modules, scripts, styles or images. See [Public modules](modules.md) for default filenames and native imports. See [resource resolution](stylesheets.md#resource-resolution). Omit optional paths that do not exist. Use `native`, `quickjs` or `v8` for the engine. A CLI engine, renderer or Ruvis checkout overrides the corresponding manifest setting. The `renderer.backend` setting defaults to `"software"`. This snapshot exposes `skia-gpu` but lacks per-frame hardware evidence. Use the default `software` renderer. Strict GPU requests return an error. See [Cargo renderer selection](cargo-apps.md#desktop-rendering). Tasks execute only via `ruvue task NAME` in the selected package directory. Each array is a program followed by literal arguments. Failures return a nonzero status. Review task programs and Cargo build scripts before running untrusted packages.

## Export and consume a component

```ts
// kit/src/index.ts
export { default as Greeting } from "./Greeting.rv"
```

```toml
# reader/Cargo.toml
[dependencies]
kit = { package = "sample-kit", path = "../kit" }
```

The [Cargo build](cargo-apps.md) generates Rust references for component dependencies.

```vue
<script setup lang="ts">
import { Greeting as Message } from "kit"
</script>
<template><window><Message /></window></template>
```

Cargo resolves direct normal dependencies for the host platform, including path, Git and registry sources. Use the Cargo dependency key after renaming. The compiler reads static named re-exports and never executes the TypeScript index. Default imports refer to files relative to the component, `@/` maps to src and additional aliases are local to each package. Component paths must stay inside the package. Public names can be renamed on import. A library check validates the source graph. Consumer builds additionally validate actual bindings and layout. Run `cargo package --list` to check that exports, components and assets are present before distributing a package.

Built-in elements use lowercase `<window>` and `<text>`. Component names are case-sensitive. Import `Window` or `Text` explicitly to use either component alongside the built-in elements. Projected text and interpolations keep their caller scope and become native text nodes at a final div outlet.

## Workspace and tools

Try the [three-package example](../examples/source-packages/Cargo.toml) from the repository root.

```sh
cd examples/source-packages
ruvue metadata --workspace --json
ruvue run -p sample-kit --smoke
ruvue test --workspace --json
ruvue task verify -p sample-reader
ruvue context -p sample-reader --json
ruvue inspect assets -p sample-reader --json
ruvue inspect kit::Greeting -p sample-reader --json
ruvue build --workspace --json
```

Use `-p NAME` for a single workspace member. Workspace check, build, test, metadata and context aggregate UI packages and skip unrelated Rust members. Applications use the configured scenario or an explicit `--scenario`. Export-only packages run the corresponding Cargo library command. JSON output includes per-member results. Project metadata contains package IDs, aliases, dependency edges, exports, tasks and asset digests. Context adds the compiled component contracts and source files for the selected application.

## Assets and incremental builds

Use a dedicated assets directory. Its files are inventoried recursively without following nested links. Keys use `@assets/path` locally and `name@version/@assets/path` for dependencies. The generated Rust lookup `ruvue_asset(key)` returns optional bytes when an asset index exists. Embedded data uses include_bytes. Copy mode writes content-addressed files beside the CLI executable. External mode inventories files but leaves delivery to the host. Deploy only copy hashes listed in the current resources.json. See [image loading](images.md).

The compiler revisits the UI graph on each invocation. Unchanged generated Rust and manifests retain their timestamps for Cargo reuse. A changed component can invalidate each consuming host. The CLI rechecks copied bytes and hashes. A warm build reports cached only when Cargo reuses the executable and the asset stage is current.

## Rust integration

For a CLI-owned desktop program, add a library with a public `fn initialize()`. The generated host calls it before window startup. Offline rendering and tests skip native initialization.

```toml
[package.metadata.ruvue.native]
manifest = "../host/Cargo.toml"
```

The [Cargo build](cargo-apps.md) generates Rust references for component dependencies.
