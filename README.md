<p align="center"><img src="docs/media/icon.svg" width="80" height="80" alt="Ruvue"></p>

# Ruvue

**Build reactive native apps with Rust, Vue-style templates and CSS.**

<sub>Implemented by OpenAI Codex.</sub>

Ruvue is a Rust-first UI framework. Describe a view in an `.rv` file, change application state in Rust and let Ruvue update the bindings. [Ruvis](https://github.com/zz-ai-creator/Ruvis) renders the window directly, without a WebView.

**Pure Rust needs no JavaScript engine.** You can also write components in TypeScript or JavaScript and mix them with Rust in the same project.

[简体中文](README.zh-CN.md) · [Quick start](#quick-start) · [Studio](#examples-and-css-libraries) · [Examples](examples/README.md) · [VS Code](#vs-code) · [Architecture](#architecture) · [Docs](docs/README.md) · [Roadmap](#roadmap)

[![Still focus timer overlooking a mountain lake at sunset](docs/media/focus.png)](examples/focus/App.rv)

**Still** · A native Rust focus timer with [Tailwind CSS layout utilities](examples/focus/utilities.css). [Source](examples/focus/App.rv) · [Interaction test](examples/focus/test.json) · [Reproduce screenshot](examples/focus/showcase.json)

## Why Ruvue?

**Write the state change once.** In Still, a Rust timer updates `seconds`. The `display` getter formats the countdown, and `{{ display }}` shows the new value. The same binding model drives conditional views, keyed lists and form fields.

**Edit a running window.** With `--watch`, compatible template and CSS changes preserve component state and skip Rust compilation, linking and process restart. If an edit is rejected, the previous view stays usable while you fix it.

| What you need | What you can use today |
|---|---|
| Reusable components | Use Rust structs and methods with [typed props, models, slots and events](docs/guide/components.md). Share components across Cargo packages. |
| Native interaction | Build [editable forms](docs/guide/testing.md) with selection, keyboard focus, accessible labels and modal dialogs. |
| Custom graphics | Use [`canvas`, `drawing` and `surface`](docs/guide/graphics.md) for immediate drawing, retained objects with hit testing, or frames from an external renderer. |
| Styling | Combine scoped CSS, shared stylesheets and [CSS libraries](docs/compatibility/libraries.md). |
| Automation and AI tools | Query [CLI capabilities](docs/guide/tooling.md), read JSON diagnostics and replay interactions with assertions on focus, values and screenshots. |

## Quick start

From the repository root, with stable Rust, Cargo and a desktop linker installed, run Still. The first launch may download dependencies and build the native host. [Setup and troubleshooting](docs/guide/start.md)

```sh
cargo build --locked -p ruvue-cli
target/debug/ruvue run examples/focus/App.rv --watch
```

Press **Start**, then **Pause**. In [App.rv](examples/focus/App.rv), change the gap in `.actions` from `16px` to `24px` and save. The buttons move apart. Press **Start** again to resume from the paused time.

To start your own Rust project, add `target/debug` to `PATH` using its absolute path, then run these commands.

```sh
ruvue new Desk
cd Desk
ruvue run --watch
```

## Single-file components

An `.rv` file brings the template, behavior and styles together. This [counter](examples/rust-counter/Counter.rv) binds a button to a Rust action and displays both the state and a computed value.

<details>
<summary>Rust · View the complete counter with scoped CSS</summary>

```vue
<template>
  <window title="Counter" width="320px" height="180px">
    <div class="stack">
      <text>Count {{ state }}</text>
      <text>Double {{ doubled }}</text>
      <button @click="increment">Increment</button>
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

[Replay the counter test](examples/rust-counter/test.json)

</details>

<details>
<summary>Rust and TypeScript · Compare two implementations of the same button</summary>

[**Rust**](examples/languages/Rust.rv)

```vue
<template>
  <window title="Counter" width="320px" height="180px">
    <button @click="add">Count {{ count }}</button>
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

[**TypeScript**](examples/languages/TypeScript.rv)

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

Both run the [same test](examples/languages/test.json). [More syntax pairs](docs/reference/syntax.md)

</details>

**Mixed mode.** A [TypeScript parent](apps/cli/tests/fixtures/rust/mixed/App.rv) passes a label to a [Rust editor](apps/cli/tests/fixtures/rust/mixed/ClearField.rv). When the user clicks Clear, the editor emits the previous value and the parent displays it. [Supported script features](docs/guide/scripts.md)

## Examples and CSS libraries

### Forma Studio · Vector poster editor

[![Native Forma Studio window with a layer list, a botanical poster and the selected flower’s properties](docs/media/studio.png)](examples/studio/App.rv)

**Rust + Drawing** · [Component source](examples/studio/App.rv) · [Interaction test](examples/studio/test.json) · [Reproduce both screenshots](examples/studio/showcase.json)

Double-click the yellow daisy. Change its fill, position or scale in **Properties**, then compare the results with **Undo** and **Redo**. The toolbar zooms the viewport while the inspector scales the selected object. Rust assigns stable IDs to vector paths so [Drawing](docs/guide/graphics.md) can identify the same flower after you zoom.

<details>
<summary>Show Preview after recoloring the artwork, moving the daisy and zooming to 110%</summary>

![Native Forma Studio preview with a lilac daisy, golden aster and ink-blue vase](docs/media/studio-preview.png)

</details>

```sh
ruvue run examples/studio/App.rv --watch
```

### More examples and CSS libraries

Try the [task list](examples/rust-tasks/App.rv) for keyed rows and child events, the [Rust workbench](examples/rust-workbench/README.md) for a multi-package application, or the [graphics example](apps/cli/tests/fixtures/rust/graphics/App.rv) for panning, zooming and hit testing.

We recommend [Tailwind CSS](https://tailwindcss.com/) for layout, spacing and typography, and [daisyUI](https://daisyui.com/) for themed buttons and badges. Generate CSS locally and load it with `<style src="./app.css"></style>`.

<details>
<summary>Compare Tailwind CSS, daisyUI, Bulma, Bootstrap, Pico CSS and Pure.css with Chrome</summary>

[![Chrome, Ruvue and absolute pixel differences](docs/media/css-gallery.png)](docs/media/css-gallery.png)

</details>

Ruvue supports a subset of HTML and CSS. The [gallery](examples/css-gallery/README.md) tests specific examples. Local differences remain in Pure.css button groups and Pico CSS keyboard focus. [Comparison and limitations](docs/compatibility/libraries.md)

## VS Code

The [Ruvue extension](editors/vscode/README.md) highlights `.rv` syntax and previews your design alongside the editor. [Install the VSIX](docs/guide/vscode.md), open an `.rv` file and click the preview icon or run **Ruvue: Open Design Preview to the Side**.

The static HTML preview shows unsaved template and local CSS edits. It does not execute project scripts. Use `ruvue run --watch` for native rendering, input and application behavior.

## Architecture

The view document is separate from compiled Rust behavior. Rust actions run directly. Only script components need QuickJS or V8. Both paths share the component model and the Ruvis renderer.

```mermaid
flowchart TD
    RV[".rv component"] --> View["Template + CSS"]
    RV --> Rust["Rust · default"]
    RV --> Script["TS / JS · optional"]
    View --> Doc["Compiled view document"]
    Rust --> Native["Compiled Rust actions"]
    Script --> VM["QuickJS / V8"]
    Doc --> Runtime["Ruvue · reactive bindings and components"]
    Native --> Runtime
    VM --> Runtime
    Runtime --> Ruvis["Ruvis · layout, text, drawing and input"]
```

### What happens when you save?

In a compatible `--watch` session, the initial build prepares the native host. Subsequent edits follow these rules.

| Change | Rust compilation and linking | Host restart | State |
|---|---|---|---|
| Template or CSS | None | No | Compatible component identities keep their state. |
| Supported TS / JS setup code | None | No | Changed instances remount. Editing the root script resets root state. |
| Rust logic or native dependencies | Rebuild affected code | Yes | Start a new session. |

Changing the engine or component registry also requires a restart. [Reload and error recovery](docs/guide/reload.md)

## Documentation and platform support

[Start here](docs/README.md) · [Templates](docs/guide/templates.md) · [Component API](docs/native-views.md) · [Elements](docs/reference/elements.md) · [CSS matrix](docs/reference/css.md) · [CLI and AI](docs/guide/tooling.md) · [Capabilities JSON](docs/reference/capabilities.json)

<details>
<summary>Browse all 38 documented elements</summary>

| Group | Elements |
|---|---|
| Window and layout | [`window`](docs/reference/elements.md#window) [`div`](docs/reference/elements.md#div) [`section`](docs/reference/elements.md#section) [`article`](docs/reference/elements.md#article) [`header`](docs/reference/elements.md#header) [`footer`](docs/reference/elements.md#footer) [`main`](docs/reference/elements.md#main) [`aside`](docs/reference/elements.md#aside) |
| Text and navigation | [`nav`](docs/reference/elements.md#nav) [`a`](docs/reference/elements.md#a) [`text`](docs/reference/elements.md#text) [`span`](docs/reference/elements.md#span) [`strong`](docs/reference/elements.md#strong) [`b`](docs/reference/elements.md#b) [`p`](docs/reference/elements.md#p) [`br`](docs/reference/elements.md#br) [`hr`](docs/reference/elements.md#hr) [`h1`](docs/reference/elements.md#h1) [`h2`](docs/reference/elements.md#h2) [`h3`](docs/reference/elements.md#h3) [`h4`](docs/reference/elements.md#h4) [`h5`](docs/reference/elements.md#h5) [`h6`](docs/reference/elements.md#h6) |
| Forms and state | [`form`](docs/reference/elements.md#form) [`label`](docs/reference/elements.md#label) [`input`](docs/reference/elements.md#input) [`textarea`](docs/reference/elements.md#textarea) [`button`](docs/reference/elements.md#button) [`switch`](docs/reference/elements.md#switch) [`select`](docs/reference/elements.md#select) [`option`](docs/reference/elements.md#option) [`progress`](docs/reference/elements.md#progress) |
| Overlays and graphics | [`dialog`](docs/reference/elements.md#dialog) [`img`](docs/reference/elements.md#img) [`svg`](docs/reference/elements.md#svg) [`canvas`](docs/reference/elements.md#canvas) [`drawing`](docs/reference/elements.md#drawing) [`surface`](docs/reference/elements.md#surface) |

</details>

Published desktop measurements cover **Windows**, including software rendering and GLES tests. See [platform evidence and performance](docs/guide/platforms.md) for the test conditions. We do not claim verified macOS or Linux desktop support here.

## Roadmap

The features above are available today within the documented limits. The following work is planned or experimental.

| Status | Direction |
|---|---|
| Next | [Separate control behavior from appearance](docs/m29-declarative.zh-CN.md) and close [CSS layout gaps](docs/css-compat-issues.zh-CN.md). |
| Planned | [Optional internationalization](docs/i18n-plan.zh-CN.md) with locale switching and fallback. |
| Prototype · paused | [Large-list windowing](docs/m22-windowing.md), keyboard interaction, runtime integration and GPU performance in real windows. |
| Deferred | [Long-session stability](docs/m28-runtime-stability.zh-CN.md), including V8 memory growth and occasional slow updates. |

## Ecosystem and license

[Ruvis](https://github.com/zz-ai-creator/Ruvis) powers native rendering. [Rufluent](https://github.com/zz-ai-creator/Rufluent) provides Fluent UI components for Ruvue.

[Contributing](AGENTS.md) · [Documentation archive](docs/archive.md) · [MIT license](LICENSE) · [Distribution](docs/licensing.md)
