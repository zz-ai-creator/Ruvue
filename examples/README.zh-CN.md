# 原生示例

新组件使用 `.rv`，兼容 `.vue` 与旧版 `.ruvue`。参阅[原生 Rust 视图、组件与热更新](../docs/native-views.zh-CN.md)，或运行 `ruvue run examples/rust-tasks/App.rv --watch`。

[English](README.md)

在仓库根目录执行。每个示例目录都提供交互测试。设置 `RUVIS_PATH` 或使用相邻的 Ruvis 仓库。通过 `--engine v8` 切换到 V8。

```sh
cargo run --locked -p ruvue-cli -- run examples/settings/Settings.rv
cargo run --locked -p ruvue-cli -- test examples/recorder/Recorder.rv --scenario examples/recorder/smoke.json --json
```

- [bindings/Bindings](bindings/Bindings.rv)
- [counter/Counter](counter/Counter.rv)
- [events/Events](events/Events.rv)
- [hello-world/App](hello-world/App.rv)
- [layouts/LayoutDemo](layouts/LayoutDemo.rv)
- [people/People](people/People.rv)
- [recorder/Recorder](recorder/Recorder.rv)
- [recorder-js/Recorder](recorder-js/Recorder.rv)
- [registry/RegistryDemo](registry/RegistryDemo.rv)
- [settings/Settings](settings/Settings.rv)

registry 示例直接导入本地面板。Recorder 使用确认组件，Recorder JS 导入独立脚本。分发示例前请阅读[分发指南](../docs/licensing.zh-CN.md)与[许可](../LICENSE)。
