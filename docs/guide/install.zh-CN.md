# 安装并运行 Ruvue 0.2

[English](install.md) · [入门](start.zh-CN.md)

安装 Rust 1.98 或更新的稳定版和原生链接器。Windows 使用 MSVC、C++ 生成工具和 Windows SDK。首次构建需下载依赖。下列命令针对 0.2.0。正式发布前使用[隔离预演](../m32.zh-CN.md)或从对应版本源码构建。

```sh
cargo install ruvue-cli --version "=0.2.0" --locked
ruvue new desk
cd desk
ruvue check --json
ruvue test --json
ruvue run --watch
```

点击 Increment 后应显示 1。保存 CSS 颜色修改，计数应保留。修改 Rust 前停止监听。CLI 命令名为 `ruvue`。单独添加同名库不会安装命令。

## 通过 Cargo 构建

默认 Rust 工程使用 `ruvue::prepared!()`。修改后先 `ruvue prepare` 再 `cargo build`。这种工作流需要保留源目录中的 `target/ruvue/app.rvui`。若需要独立 Cargo 程序，请在另一个项目中采用下方构建脚本方式。将[计数器](../../examples/counter/Rust.rv)复制为 `src/App.rv`。

```toml
# Cargo.toml
[package]
name = "desk"
version = "0.1.0"
edition = "2024"

[package.metadata.ruvue]
entry = "src/App.rv"

[dependencies]
ruvue = "0.2"

[build-dependencies]
ruvue-build = "0.2"
```

```rust
// build.rs
fn main() {
    ruvue_build::compile_rust().unwrap();
}
```

```rust
// src/main.rs
ruvue::app!();
```

执行 `cargo run` 构建并打开应用。`cargo build --release` 将视图嵌入程序。这种方式修改模板或 CSS 可能触发 Cargo 重建。实时开发使用 CLI watch。分发时应一并提供必要的外部资源、许可声明和平台库。

## 选择脚本引擎

Rust 库默认不启用 JS 引擎。TS 可使用 `ruvue new notes --lang ts --engine quickjs`。JS 可使用 `ruvue new notes-js --lang js --engine v8`。两者均需原生工具链。V8 可能下载平台专用二进制文件，Windows 下建议将 Cargo 主目录和 V8 构建目录放在同一磁盘。纯脚本应用使用 `ruvue_build::compile()` 和 `ruvue::run!()`。混合 Rust 入口需要配套的引擎特性和运行时配置。详见[引擎边界](reload.zh-CN.md)。

Ruvis 0.2 默认通过注册表解析。本地覆盖仅用于联调。安装版 CLI 在项目目录外缓存生成的宿主，可用 `ruvue cache info --json` 查看位置。
