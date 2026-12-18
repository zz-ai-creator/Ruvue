# Native examples

Use `.rv` for new components. Existing `.vue` and `.ruvue` files remain supported. See [Native Rust views, components and live updates](../docs/native-views.md) or run `ruvue run examples/rust-tasks/App.rv --watch`.

[简体中文](README.zh-CN.md)

Run from the workspace root. Each example has a smoke scenario in its directory. Set `RUVIS_PATH` or use a sibling Ruvis checkout. Select V8 with `--engine v8`.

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

The registry example imports a local panel. Recorder uses a component for confirmation. Recorder JS imports a relative script. See the [distribution guide](../docs/licensing.md) and [license](../LICENSE) before shipping examples.
