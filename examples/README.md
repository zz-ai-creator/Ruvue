# Native examples

[简体中文](README.zh-CN.md) · [Setup](../docs/guide/start.md) · [Syntax pairs](../docs/reference/syntax.md)

[Pulse Dashboard](#pulse-dashboard) · [Forma Studio](#forma-studio) · [Still](#still) · [Component syntax](#component-syntax)

[Delivery estimate](shipping/src/App.rv) · [Business rules](shipping/rates/src/lib.rs) · [UI-first workflow](../docs/guide/reload.md)

## Pulse Dashboard

**Rust + daisyUI** · Music analytics dashboard. [Component source](dashboard/App.rv) · [Interaction test](dashboard/test.json) · [Layout checks and screenshots](dashboard/README.md)

[![Pulse in light mode with stream, listening hour and save trends, daily bars and a device breakdown](../docs/media/dashboard.png)](dashboard/App.rv)

Choose **Previous week** to compare two weeks of sample data. The totals, sparklines and device mix update together. Click a weekday below the bars for exact figures. Switching to **Dark theme** keeps the selected week and day.

Rust draws the sparklines and donut with `CanvasSource`. The `data-theme` binding switches daisyUI themes. At 960px and below the charts stack vertically. At 640px and below the metric cards also switch to a single column.

<details>
<summary>See dark mode and responsive layouts at 1120px, 760px and 390px</summary>

![Pulse in dark mode with the previous week's data](../docs/media/dashboard-dark.png)

<img src="../docs/media/dashboard-760.png" width="58%" alt="At 760px the device chart moves below the bars"> <img src="../docs/media/dashboard-390.png" width="30%" alt="At 390px the metrics and charts use a single column">

</details>

```sh
ruvue run examples/dashboard/App.rv --watch
```

## Forma Studio

[![Native Forma Studio window with a layer list, a botanical poster and the selected flower’s properties](../docs/media/studio.png)](studio/App.rv)

**Rust + Drawing** · [Component source](studio/App.rv) · [Interaction test](studio/test.json) · [Reproduce both screenshots](studio/showcase.json)

Double-click the yellow daisy. Change its fill, position or scale in **Properties**, then compare the results with **Undo** and **Redo**. The toolbar zooms the viewport while the inspector scales the selected object. Rust assigns stable IDs to vector paths so [Drawing](../docs/guide/graphics.md) can identify the same flower after you zoom.

<details>
<summary>Show Preview after recoloring the artwork, moving the daisy and zooming to 110%</summary>

![Native Forma Studio preview with a lilac daisy, golden aster and ink-blue vase](../docs/media/studio-preview.png)

</details>

```sh
ruvue run examples/studio/App.rv --watch
```

## Still

[![Still focus timer overlooking a mountain lake at sunset](../docs/media/focus.png)](focus/App.rv)

**Still** · A native Rust focus timer with [Tailwind CSS layout utilities](focus/utilities.css). [Source](focus/App.rv) · [Interaction test](focus/test.json) · [Reproduce screenshot](focus/showcase.json)

```sh
ruvue run examples/focus/App.rv --watch
```

## CSS library comparisons

Try the [task list](rust-tasks/App.rv) for keyed rows and child events, the [Rust workbench](rust-workbench/README.md) for a multi-package application, or the [graphics example](../apps/cli/tests/fixtures/rust/graphics/App.rv) for panning, zooming and hit testing.

We recommend [Tailwind CSS](https://tailwindcss.com/) for layout, spacing and typography, and [daisyUI](https://daisyui.com/) for themed buttons and badges. Generate CSS locally and load it with `<style src="./app.css"></style>`.

<details>
<summary>Compare Tailwind CSS, daisyUI, Bulma, Bootstrap, Pico CSS and Pure.css with Chrome</summary>

[![Chrome, Ruvue and absolute pixel differences](../docs/media/css-gallery.png)](../docs/media/css-gallery.png)

</details>

Ruvue supports a subset of HTML and CSS. The [gallery](css-gallery/README.md) tests specific examples. The Pure.css buttons now share one row in this capture. For Pico CSS, compare the immediate and settled focus measurements. [Comparison and limitations](../docs/compatibility/libraries.md)

## Component syntax

An `.rv` file brings the template, behavior and styles together. This [counter](rust-counter/Counter.rv) binds a button to a Rust action and displays both the state and a computed value.

<details>
<summary>Rust · View the complete counter with scoped CSS</summary>

```vue
<template>
  <window title="Counter" width="320px" height="180px">
    <div class="stack">
      <text>Count {{ state }}</text>
      <text>Double {{ doubled }}</text>
      <button @click="increment()">Increment</button>
    </div>
  </window>
</template>
<script lang="rust">
type State = i32;

fn increment(n: &mut State) {
    *n = n.saturating_add(1);
}

fn doubled(n: &State) -> i32 {
    n.saturating_mul(2)
}
</script>
<style scoped>
.stack { display: flex; flex-direction: column; gap: 8px; padding: 16px; }
</style>
```

[Replay the counter test](rust-counter/test.json)

</details>

<details>
<summary>Rust and TypeScript · Compare two implementations of the same button</summary>

[**Rust**](languages/Rust.rv)

```vue
<template>
  <window title="Counter" width="320px" height="180px">
    <button @click="add()">Count {{ count }}</button>
  </window>
</template>
<script lang="rust">
#[derive(Default)]
struct State {
    count: i32,
}

impl State {
    fn add(&mut self) {
        self.count += 1;
    }
}
</script>
```

[**TypeScript**](languages/TypeScript.rv)

```vue
<template>
  <window title="Counter" width="320px" height="180px">
    <button @click="add">Count {{ count }}</button>
  </window>
</template>
<script setup lang="ts">
const count = ref(0)
function add(): void {
    count.value++
}
</script>
```

Both run the [same test](languages/test.json). [More syntax pairs](../docs/reference/syntax.md)

</details>

## Run and test

[CSS Gallery](css-gallery/README.md) compares six separate native style examples with Chrome.

Run from the repository root. Start with Rust. For a script comparison use the same scenario and specify QuickJS or V8.

```sh
ruvue run examples/hello-world/Rust.rv --watch
ruvue test examples/events/Rust.rv --scenario examples/events/smoke.json
ruvue test examples/events/Events.rv --engine quickjs --scenario examples/events/smoke.json
```

| Task | Rust | Script comparison | Test |
|---|---|---|---|
| Pulse music dashboard | [App.rv](dashboard/App.rv) | Rust + daisyUI | [JSON](dashboard/test.json) |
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

The original fixtures retain their script engines for compatibility tests. Recorder covers timers and JS imports. Settings and typography exercise script components. Native bridge and surface examples need their respective producer or platform setup. The bitmap remount example submits one frame and shows it again after the surface remounts.

[Recorder](recorder/Recorder.rv) · [JS](recorder-js/Recorder.rv) · [Settings](settings/Settings.rv) · [Typography](typography) · [Bridge](native-bridge) · [Bitmap](bitmap) · [Surface](surface) · [Bitmap remount](bitmap-toggle) · [Packages](source-packages) · [CSS UI](../docs/compatibility/libraries.md)

[Distribution](../docs/licensing.md) · [MITNC-1.0](../LICENSE)
