# Cargo source packages

Cargo manages component dependencies and versions. The [sample workspace](../examples/source-packages/) includes an application, a direct dependency and a transitive dependency.

## Export a component

Declare a unique `links` key, a dependency on `ruvue-runtime` and a build dependency on `ruvue-build` in the library manifest. The [library build script](../examples/source-packages/kit/build.rs) calls `ruvue_build::export()`. The manifest defines the public names.

```toml
[package.metadata.ruvue.styles]
"theme.css" = "src/theme.css"

[package.metadata.ruvue.components]
Greeting = "src/Greeting.rv"
```

## Use the component

The [application manifest](../examples/source-packages/reader/Cargo.toml) names its direct dependency `kit`. The application build script calls `ruvue_build::compile_rust()`. Import the component using the Rust module path.

```html
<script lang="rust">
use kit::views::Greeting;
struct State { result: String }
fn init() -> State {
    State { result: kit::label(sample_reader::decimal(kit::twice(kit::initial()))) }
}
</script>

<template>
  <window title="Reader" width="320px" height="180px">
    <div class="stack">
      <Greeting />
      <text>Reader application</text>
      <text>{{ result }}</text>
    </div>
  </window>
</template>

<style scoped>
@import "kit/theme.css";
.stack { display: flex; flex-direction: column; }
</style>
```

The package test checks asset renames, transitive updates and access to private components.

```sh
python tools/cargo-native.py
```
