# Cargo 原生应用

[English](cargo-apps.md) · [工程配置](source-packages.zh-CN.md) · [示例工作区](../examples/source-packages/Cargo.toml)

## Rust 应用

默认[项目模板](../apps/cli/src/project.rs)使用 `ruvue::prepared!()`，保留生成的程序入口。将同版本 CLI 加入 PATH，在仓库根目录执行下列命令。

```sh
ruvue new desk
cd desk
ruvue prepare
cargo run
```

直接使用 Cargo 构建时，源码变更后先重新执行 `ruvue prepare`。交互开发使用 `ruvue run --watch`。若需在 Cargo 构建期生成应用，请另建工程，按照[构建脚本示例](guide/install.zh-CN.md)配对使用 `ruvue_build::compile_rust()` 和 `ruvue::app!()`。

## 桌面渲染

默认使用软件渲染。当前开发版的 Windows 应用可在 `Cargo.toml` 中合并以下配置，通过 `ruvue/gpu` 启用 `ruvis/gpu`。Ruvis 选择图形后端，管理设备和驱动接口。

```toml
[package.metadata.ruvue.renderer]
backend = "gpu"

[features]
gpu = ["ruvue/gpu"]
```

使用 `ruvue::prepared!()` 时，修改配置后重新运行 `ruvue prepare`。执行 `cargo run --features gpu`，使应用特性与渲染配置保持一致。切回软件渲染时将 `backend` 设为 `"software"`，省略 `--features gpu`。使用 CLI 构建或运行时可通过 `--renderer gpu` 请求加速。

## 脚本应用

[示例工程](../examples/source-packages/reader/Cargo.toml)启用 `ruvue/quickjs`，以 `kit` 为别名导入 `sample-kit`。其构建脚本调用 `ruvue_build::compile()`，程序入口调用 `ruvue::run!()`。[运行库](../crates/ruvue/Cargo.toml)默认不启用脚本引擎，手写清单时须显式选择。在仓库根目录运行示例。

```sh
cargo run --locked --manifest-path examples/source-packages/Cargo.toml -p sample-reader -- --smoke
```

## 组件库

组件库在 `package.links` 声明唯一名称，如 `ruvue_sample_kit`，使用 [默认索引](modules.zh-CN.md)，或在 `package.metadata.ruvue.exports` 指定路径。参考 [sample-kit](../examples/source-packages/kit/Cargo.toml)。在 build.rs 调用 `ruvue_build::export()`，在库根引入 OUT_DIR 下的 `ruvue_imports.rs`。纯源码库无需引入运行时，由应用统一选择。

Cargo 只向直接依赖方提供 links 元数据。叶子包可通过 `cargo::metadata=ruvue_root` 和 `cargo::metadata=ruvue_version` 传递清单目录与版本。组合库还通过 `ruvue_deps` 转发子依赖描述文件。编译器按组件所属包解析导入。仅支持 `[dependencies]` 下的直接普通依赖，可重命名或继承工作区依赖名。同一依赖图内每个 links 值只能有一个提供方。避免同时引入同一提供方的多个版本或使用平台专属别名。

构建读取 Cargo 传递的描述文件及清单，无需递归调用 Cargo 或外部编译器。生成的 Rust 导入使用依赖的实际名称。构建脚本只写入 OUT_DIR。应用资源键为 `@assets/file`，依赖资源键为 `name@version/@assets/file`。嵌入资源使用 Rust 依赖追踪，外部文件由宿主管理。复制模式请使用 CLI 打包。
