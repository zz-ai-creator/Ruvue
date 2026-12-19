# Native examples

[简体中文](README.zh-CN.md) · [Setup](../docs/guide/start.md) · [Syntax pairs](../docs/reference/syntax.md)

[CSS Gallery](css-gallery/README.md) compares six separate native style examples with Chrome.

Run from the repository root. Start with Rust. For a script comparison use the same scenario and specify QuickJS or V8.

```sh
ruvue run examples/hello-world/Rust.rv --watch
ruvue test examples/events/Rust.rv --scenario examples/events/smoke.json
ruvue test examples/events/Events.rv --engine quickjs --scenario examples/events/smoke.json
```

| Task | Rust | Script comparison | Test |
|---|---|---|---|
| Forma Studio vector poster editor | [App.rv](studio/App.rv) | Rust + Drawing | [JSON](studio/test.json) |
| Still focus timer | [App.rv](focus/App.rv) | Rust only | [JSON](focus/test.json) |
| First click | [Rust.rv](languages/Rust.rv) | [TypeScript.rv](languages/TypeScript.rv) | [JSON](languages/test.json) |
| Edit and reset | [Rust.rv](hello-world/Rust.rv) | [App.rv](hello-world/App.rv) | [JSON](hello-world/smoke.json) |
| Switch and derived label | [Rust.rv](counter/Rust.rv) | [Counter.rv](counter/Counter.rv) | [JSON](counter/smoke.json) |
| Two editors, one field | [Rust.rv](bindings/Rust.rv) | [Bindings.rv](bindings/Bindings.rv) | [JSON](bindings/smoke.json) |
| Child events | [Rust.rv](events/Rust.rv) | [Events.rv](events/Events.rv) | [JSON](events/smoke.json) |
| Component slots | [Rust.rv](registry/Rust.rv) | [RegistryDemo.rv](registry/RegistryDemo.rv) | [JSON](registry/smoke.json) |
| Search and filter | [Rust.rv](people/Rust.rv) | [People.rv](people/People.rv) | [JSON](people/smoke.json) |
| Keyed rows | [Rust.rv](layouts/Rust.rv) | [LayoutDemo.rv](layouts/LayoutDemo.rv) | [JSON](layouts/smoke.json) |
| Image load and error | [Rust.rv](images/Rust.rv) | [App.rv](images/App.rv) | [JSON](images/smoke.json) |

## Continue in Rust

[Counter](rust-counter/Counter.rv) · [Tags](rust-counter/Tags.rv) · [Tasks](rust-tasks/App.rv) · [Jobs](rust-jobs/App.rv) · [Cargo](rust-app) · [Workbench](rust-workbench)

## Specialized examples

The original fixtures retain their script engines for compatibility tests. Recorder covers timers and JS imports. Settings and typography exercise script components. Native bridge, bitmap, surface and texture need their own producer or platform setup.

[Recorder](recorder/Recorder.rv) · [JS](recorder-js/Recorder.rv) · [Settings](settings/Settings.rv) · [Typography](typography) · [Bridge](native-bridge) · [Bitmap](bitmap) · [Surface](surface) · [Texture](texture) · [Packages](source-packages) · [CSS UI](../docs/compatibility/libraries.md)

[Distribution](../docs/licensing.md) · [MIT](../LICENSE)
