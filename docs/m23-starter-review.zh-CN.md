# M23.0 新建 Rust 应用复审

`ruvue new counter` 生成 `src/App.rv`、标准 Rust 脚本和 `ruvue::prepared!()` 入口。应用显式选择 native，关闭 ruvue 默认 feature，无 build.rs。手动使用 Cargo 前需执行 `ruvue prepare`。现有 crate 默认 feature 暂留 QuickJS，已有工程和 `init` 继续保留兼容路径。需要脚本的项目在新建时使用 `--lang js` 或 `--lang ts`，可选 `--engine v8`。冲突组合在创建目录前失败。

## Windows 实测

- 空目录生成后执行 `ruvue check`、`ruvue test`、`ruvue run --smoke`。原生软件窗口首帧通过，初值 0、点击 Increment、结果 1。报告 `requiresVm=false`。`cargo tree --edges normal,build` 未见 QuickJS 或 V8，准备后 `cargo build --release --locked` 通过。
- TS 和 JS 各在 QuickJS、V8 运行相同交互。可复跑 `cargo test -p ruvue-cli --test cli starter_engine_matrix -- --ignored`。另跑旧模块缓存、桥接事件与句柄、跨文件 TS/JS 三项集成测试，全部通过。
- `python tools/check-rust-view.py CLI --cargo` 通过。固定 CLI 时，直接 Cargo 和开发宿主修改模板、CSS 都没有编译单元或链接，修改 Rust 函数体各有一个编译单元。首次交叉运行时更换了 CLI 生成器，模板步骤出现一次 rust_counter 链接。此次失败保留，跨生成器版本不承诺复用。
- 默认项目切换不覆盖 TS/JS 与 Rust 的混合组件契约。回退新建模板可显式指定 `--lang js`，不自动迁移现有文件。跨包、生命周期、脚本适配与规模验收继续按[路线图](rust-first.zh-CN.md)实施。
