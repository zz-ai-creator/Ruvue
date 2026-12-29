# 运行第一个组件

[English](start.md) · [文档](../README.zh-CN.md) · [安装与 Cargo 集成](install.zh-CN.md)

## 仓库示例

当前开发版使用仓库内 `vendor/ruvis` 的 Ruvis 快照。Windows 下需将生成的 `icudtl.dat` 与可执行文件一同交付到同一目录。CLI 在生成宿主前核对源码指纹。该快照尚无对应的公开发行包。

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
显式指定 Ruvis 路径时，CLI 依次读取 `--ruvis-path`、相对于清单的 `ruvis-path` 和 `RUVIS_PATH`。请使用与开发版指纹匹配的快照。
