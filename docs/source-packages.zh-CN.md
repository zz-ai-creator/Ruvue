# Cargo 源码包

[English](source-packages.md) · [配置结构](ruvue.schema.json) · [CLI 环境要求](cli.zh-CN.md)

Cargo 管理包、版本、依赖和 Rust 构建。Ruvue 编译界面源码。应用入口和组件导出相互独立，引用组件不会执行依赖包的应用。

## 创建工程

```sh
ruvue new desk
cd desk
ruvue check --json
ruvue prepare
cargo run -- --smoke
ruvue test --json
```

新项目包含 Rust 入口、计数器、资源目录和场景。先执行 `ruvue prepare`，再用 `cargo run` 启动。已有项目使用 `ruvue init` 保留原入口，再按 [Cargo 集成](cargo-apps.zh-CN.md) 接入。

项目只读取 Cargo.toml。从指定文件或工作目录向上查找，也可通过 `--manifest-path PATH` 指定。保留单文件执行方式。原 JSON 配置需手动迁入下表，Ruvis 可选源码路径字段改为 `ruvis-path`。相对配置路径以声明清单为基准。`ruvue schema` 输出元数据表的 JSON Schema。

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

提供 entry 或至少一项公开导出（exports、modules、scripts、styles、images）。默认文件名与原生导入见 [公开模块](modules.zh-CN.md)。参见[统一资源解析](stylesheets.zh-CN.md#统一资源解析)。未使用的可选路径可以省略。引擎可选 native、quickjs 或 v8。CLI 参数优先于清单的引擎、渲染器和 Ruvis 路径设置。`renderer.backend` 默认值为 `"software"`。当前快照支持 `skia-gpu`，但缺少逐帧硬件加速证明。请使用默认的 `software`。严格 GPU 请求会报错。参见 [Cargo 渲染器配置](cargo-apps.zh-CN.md#桌面渲染)。仅通过 `ruvue task NAME` 显式启动任务。程序在包根目录运行，数组首项是程序，其余是独立参数。失败时退出码非零。运行第三方工程前应检查任务与 Cargo 构建脚本。

## 导出和引用组件

```ts
// kit/src/index.ts
export { default as Greeting } from "./Greeting.rv"
```

```toml
# reader/Cargo.toml
[dependencies]
kit = { package = "sample-kit", path = "../kit" }
```

Cargo 原生应用使用 [构建流程](cargo-apps.zh-CN.md)，由构建脚本生成组件依赖引用。

```vue
<script setup lang="ts">
import { Greeting as Message } from "kit"
</script>
<template><window><Message /></window></template>
```

Cargo 按当前宿主平台解析直接普通依赖，包括路径、Git 和注册表来源。重命名后使用依赖键。编译器只读取静态具名再导出，不执行 TypeScript 索引。默认导入按组件文件解析，`@/` 默认为 src，其他别名在包内生效。组件路径须位于包内。库检查验证源文件依赖图，消费应用编译时进一步验证绑定和布局。分发前用 `cargo package --list` 确认导出索引、组件及资源均已包含。

内建元素使用小写 `<window>` 和 `<text>`。组件名区分大小写。`Window` 和 `Text` 需要显式导入，可与内建元素在同一模板中使用。插槽中的文字和插值保留调用方作用域，在最终的 div 出口生成原生文字节点。

## 工作区与工具

从仓库根目录运行[三层依赖示例](../examples/source-packages/Cargo.toml)。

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

用 `-p NAME` 选择成员。工作区支持 check、build、test、metadata 和 context，按成员汇总结果，跳过普通 Rust 包。应用使用配置的场景或 `--scenario`。纯组件库使用对应的 Cargo 库命令。元数据包含包标识、别名、依赖关系、导出、任务和资源摘要。应用上下文还包含编译后的组件接口和来源文件。

## 资源与增量构建

资源使用独立目录，递归建立索引，不跟随目录内的链接。本包键为 `@assets/path`，依赖键为 `name@version/@assets/path`。存在资源时，生成的 Rust 函数 `ruvue_asset(key)` 可读回内嵌或复制的字节。embed 使用 include_bytes，copy 按内容摘要复制到 CLI 程序旁，external 仅编目，交付由宿主负责。分发时只复制当前 resources.json 引用的文件。图片标签和网络资源提供器单独实施。

每次调用重新分析界面依赖。未变化的生成源码与清单保留时间戳，由 Cargo 复用编译结果。共享组件变化可触发多个应用重建。CLI 校验复制文件和摘要。只有 Cargo 复用了程序且资源仍有效，构建才报告缓存命中。

## Rust 集成

CLI 管理桌面入口时，可接入公开 `fn initialize()` 的 Rust 库。生成宿主在窗口启动前调用它。离屏渲染和场景测试跳过原生初始化。

```toml
[package.metadata.ruvue.native]
manifest = "../host/Cargo.toml"
```

Cargo 原生应用使用 [构建流程](cargo-apps.zh-CN.md)，由构建脚本生成组件依赖引用。
