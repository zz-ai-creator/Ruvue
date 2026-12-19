# 运行第一个组件

[English](start.md) · [文档](../README.zh-CN.md)

在仓库根目录操作。准备稳定版 Rust、Cargo 和平台链接器。Windows 使用 MSVC 工具链，并安装带 Windows SDK 的 Visual Studio C++ 构建工具。首次拉取依赖需要联网。将构建后的 `target/debug` 目录加入 PATH，便于执行后续命令。

```sh
cargo build --locked -p ruvue-cli
target/debug/ruvue check examples/rust-counter/Counter.rv --json
target/debug/ruvue test examples/rust-counter/Counter.rv --scenario examples/rust-counter/test.json --json
target/debug/ruvue run examples/rust-counter/Counter.rv --watch
```

测试点击 Increment 并按空格，检查 Count 2 和 Double 4。最后一条命令打开桌面窗口。修改间距并保存即可观察变化。修改 Rust 动作前先停止监听。

## 新建 Cargo 工程

```sh
ruvue new Desk
cd Desk
ruvue check --json
ruvue run --watch
```

由 `Cargo.toml` 管理依赖和入口。工作区内用 `-p NAME` 选择包。直接使用 `ruvue::prepared!()` 时，修改源码后先运行 `ruvue prepare`，再运行 Cargo。参见 [Rust 工程](../../examples/rust-app)和 [CLI](../cli.zh-CN.md)。

解析 Ruvis 失败时，依次检查 `--ruvis-path`、清单的 `ruvis-path`、`RUVIS_PATH` 和相邻 Ruvis 仓库。显式路径错误会直接失败。未找到相邻仓库时 CLI 可解析锁定依赖。请使用与 Cargo.lock 匹配的版本。
