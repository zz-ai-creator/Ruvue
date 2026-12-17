# Native examples

[简体中文](README.zh-CN.md)

Run from the workspace root. Each example has a smoke scenario in its directory. Set `RUVIS_PATH` or use a sibling Ruvis checkout. Select V8 with `--engine v8`.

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

The registry example imports a local panel. Recorder uses a component for confirmation. Recorder JS imports a relative script. See the [distribution guide](../docs/licensing.md) and [license](../LICENSE) before shipping examples.
