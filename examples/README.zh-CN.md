# 原生示例

[English](README.md)

在仓库根目录执行。每个示例目录都提供交互测试。设置 `RUVIS_PATH` 或使用相邻的 Ruvis 仓库。通过 `--engine v8` 切换到 V8。

```sh
cargo run --locked -p ruvue-cli -- run examples/settings/Settings.ruvue
cargo run --locked -p ruvue-cli -- test examples/recorder/Recorder.ruvue --scenario examples/recorder/smoke.json --json
```

- [bindings/Bindings](bindings/Bindings.ruvue)
- [counter/Counter](counter/Counter.ruvue)
- [events/Events](events/Events.ruvue)
- [hello-world/App](hello-world/App.ruvue)
- [layouts/LayoutDemo](layouts/LayoutDemo.ruvue)
- [people/People](people/People.ruvue)
- [recorder/Recorder](recorder/Recorder.ruvue)
- [recorder-js/Recorder](recorder-js/Recorder.ruvue)
- [registry/RegistryDemo](registry/RegistryDemo.ruvue)
- [settings/Settings](settings/Settings.ruvue)

registry 示例直接导入本地面板。Recorder 使用确认组件，Recorder JS 导入独立脚本。分发示例前请阅读[分发指南](../docs/licensing.zh-CN.md)与[许可](../LICENSE)。
