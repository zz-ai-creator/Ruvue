# Cargo 源码包

用 Cargo 管理组件依赖和版本。[完整工作区](../examples/source-packages/)包含应用、直接依赖和传递依赖。

## 导出组件

在库的 Cargo.toml 中声明唯一的 `links`、`ruvue-runtime` 依赖和 `ruvue-build` 构建依赖。[库的构建脚本](../examples/source-packages/kit/build.rs) 调用 `ruvue_build::export()`。公开名称以清单为准。

```toml
[package.metadata.ruvue.styles]
"theme.css" = "src/theme.css"

[package.metadata.ruvue.components]
Greeting = "src/Greeting.rv"
```

## 在应用中使用

在[应用清单](../examples/source-packages/reader/Cargo.toml) 中为直接依赖指定名称 `kit`。应用的构建脚本调用 `ruvue_build::compile_rust()`。界面通过 Rust 模块路径引用组件。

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

运行库内跨包验收可检查资源重命名、传递依赖更新和未导出组件的访问错误。

```sh
python tools/cargo-native.py
```
