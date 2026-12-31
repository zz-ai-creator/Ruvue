# 工程目录与构建

[English](workspace.md) · 简体中文

[虚拟工作区](../Cargo.toml)集中管理包元数据、本地依赖和检查规则。成员共用根目录的 Cargo.lock。可复用库放在 crates 下，应用放在 apps 下。

| 包 | 职责 |
|---|---|
| [ruvue](../crates/ruvue/src/lib.rs) | 应用运行入口和传递依赖 |
| [ruvue-build](../crates/ruvue-build/src/lib.rs) | Cargo 构建脚本、包解析与代码生成 |
| [ruvue-parser](../crates/ruvue-parser/src/lib.rs) | 借用源码分块、定位字节偏移 |
| [ruvue-css](../crates/ruvue-css/src/lib.rs) | CSS 语法、值、媒体条件、关键帧及诊断偏移 |
| [ruvue-view](../crates/ruvue-view/src/lib.rs) | 监听计划、视图模型与 RVUI 编解码 |
| [ruvue-compiler](../crates/ruvue-compiler/src/lib.rs) | 模板、源元素、样式表解析路径、组件接口与 UI IR |
| [ruvue-backend-ruvis](../crates/ruvue-backend-ruvis/src/lib.rs) | 能力版本、导入图、组件契约检查与静态 Rust 生成 |
| [ruvue-cli](../apps/cli/src/main.rs) | `ruvue` 命令、项目配置、桌面与预览宿主生成 |

默认构建包含解析器、CSS 规则库、编译器、Ruvis 适配层和 CLI。使用脚本的项目需要 CLI 能访问源码工作区。

## 验证

在仓库根目录执行下列命令。调用 `ruvue_parser::parse` 时，本地依赖指向 `crates/ruvue-parser`。

```sh
cargo metadata --locked --no-deps --format-version 1
cargo build --locked --bin ruvue
cargo run --locked -p ruvue-cli -- check examples/settings/Settings.rv
cargo test --workspace --locked
cargo package --locked -p ruvue-parser
```

```powershell
pwsh -File tools/verify.ps1
```
