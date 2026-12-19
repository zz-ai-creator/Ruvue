<p align="center"><img src="docs/media/icon.svg" width="80" height="80" alt="Ruvue"></p>

# Ruvue

**Build native apps with Vue-style templates, CSS and Rust.**

Write the UI and its behavior in one `.rv` file. [Ruvis](https://github.com/zz-ai-creator/Ruvis) handles layout, text, drawing and input directly. Desktop apps need no WebView. A pure Rust app ships without a JavaScript engine.

**Edit a template or style while the app is running.** Save to update the window and keep compatible Rust state, with no Rust compilation, linking or process restart.

[简体中文](README.zh-CN.md) · [Quick start](#quick-start) · [Docs](docs/README.md) · [Elements](docs/reference/elements.md) · [CSS](docs/reference/css.md) · [Examples](examples/README.md)

## Preview .rv files in VS Code

The **Ruvue extension for VS Code** provides syntax highlighting and a side-by-side design preview. Install the [VSIX](docs/guide/vscode.md), open an `.rv` file, then click the preview icon or run **Ruvue: Open Design Preview to the Side**. Template and CSS edits appear as you type, even before saving. Use `ruvue run --watch` to execute Rust and check native rendering.

## In action

[![Two tasks with the first marked complete](docs/media/tasks.png)](examples/rust-tasks/App.rv)

[Task list](examples/rust-tasks/App.rv) · [Editor component](examples/rust-tasks/Entry.rv) · [Replay the screenshot](examples/rust-tasks/showcase.json)

Type a task, add a second one and reverse their order. Each row keeps its identity through a stable key. The editor sends the title to its parent with a typed Rust event.

## Quick start

From this checkout with stable Rust, Cargo and a desktop linker installed, run the following commands. The first build may download dependencies and build a native host. [Setup and troubleshooting](docs/guide/start.md).

```sh
cargo build --locked -p ruvue-cli
target/debug/ruvue run examples/rust-counter/Counter.rv --watch
```

Click Increment twice. Change `gap: 8px` to `gap: 16px` and save. The counter stays at 2 while the controls move apart.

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

[Complete file](examples/rust-counter/Counter.rv) · [Test scenario](examples/rust-counter/test.json)

## What you can build

| Need | Ruvue feature |
|---|---|
| Reusable views | [Components](docs/guide/components.md) with typed props, models, slots, events and lifecycle hooks |
| Reactive screens | [Template expressions](docs/guide/templates.md), conditionals and keyed lists |
| Forms | Native editing, focus, labels, selection and [accessibility testing](docs/guide/testing.md) |
| Custom graphics | [Canvas, drawing and surface](docs/guide/graphics.md) for commands, retained objects or external frames |
| Automation | [CLI and AI tools](docs/guide/tooling.md) for structured diagnostics, contracts and scenario tests |

## Scripts and live updates

Rust is the default. Choose JavaScript or erasable TypeScript with QuickJS or V8 when you need a script runtime. [Language guide](docs/guide/scripts.md).

| Saved change in a compatible watch session | Effect |
|---|---|
| Template or CSS | Update the view in place, retain compatible state |
| TS or JS setup | Remount changed script instances without rebuilding or restarting the native host |
| Rust code, engine or native dependencies | Restart the session and rebuild affected native code as needed |

Both `run --watch` and `preview --watch` support live updates. See [state and recovery](docs/guide/reload.md) for restrictions.

## Elements and CSS

Browse [38 element contracts](docs/reference/elements.md), including `input`, `select`, `progress`, `nav` and `strong`. The [CSS matrix](docs/reference/css.md) tests declarations on specific elements. Ruvue implements a subset of HTML and CSS. The [six-library gallery](docs/compatibility/libraries.md) shows Chrome and native output side by side, including local differences.

| Group | Elements |
|---|---|
| Window and layout | [`window`](docs/reference/elements.md#window) [`div`](docs/reference/elements.md#div) [`section`](docs/reference/elements.md#section) [`article`](docs/reference/elements.md#article) [`header`](docs/reference/elements.md#header) [`footer`](docs/reference/elements.md#footer) [`main`](docs/reference/elements.md#main) [`aside`](docs/reference/elements.md#aside) |
| Text and navigation | [`nav`](docs/reference/elements.md#nav) [`a`](docs/reference/elements.md#a) [`text`](docs/reference/elements.md#text) [`span`](docs/reference/elements.md#span) [`strong`](docs/reference/elements.md#strong) [`b`](docs/reference/elements.md#b) [`p`](docs/reference/elements.md#p) [`br`](docs/reference/elements.md#br) [`hr`](docs/reference/elements.md#hr) [`h1`](docs/reference/elements.md#h1) [`h2`](docs/reference/elements.md#h2) [`h3`](docs/reference/elements.md#h3) [`h4`](docs/reference/elements.md#h4) [`h5`](docs/reference/elements.md#h5) [`h6`](docs/reference/elements.md#h6) |
| Forms and state | [`form`](docs/reference/elements.md#form) [`label`](docs/reference/elements.md#label) [`input`](docs/reference/elements.md#input) [`textarea`](docs/reference/elements.md#textarea) [`button`](docs/reference/elements.md#button) [`switch`](docs/reference/elements.md#switch) [`select`](docs/reference/elements.md#select) [`option`](docs/reference/elements.md#option) [`progress`](docs/reference/elements.md#progress) |
| Overlays and graphics | [`dialog`](docs/reference/elements.md#dialog) [`img`](docs/reference/elements.md#img) [`svg`](docs/reference/elements.md#svg) [`canvas`](docs/reference/elements.md#canvas) [`drawing`](docs/reference/elements.md#drawing) [`surface`](docs/reference/elements.md#surface) |

## Platforms and performance

Windows is the measured desktop environment for this snapshot. The CLI lists software and GLES renderers. [Platform evidence](docs/guide/platforms.md) distinguishes desktop tests from offline rendering.

On Windows, 30 measured template and CSS saves in the [native controls example](examples/rust-counter/Tags.rv) took **225 ms median and 243 ms P95** from save to automation observation. This includes file watching and polling. [Method and long sessions](docs/guide/platforms.md).

## Project and license

[Ruvis](https://github.com/zz-ai-creator/Ruvis) provides the renderer. [Rufluent](https://github.com/zz-ai-creator/Rufluent) is a separate component library. [Contributor guide](AGENTS.md) · [Documentation archive](docs/archive.md) · [MIT license](LICENSE) · [Distribution](docs/licensing.md).
