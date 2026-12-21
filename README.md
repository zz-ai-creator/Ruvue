<p align="center"><img src="docs/media/icon.svg" width="80" height="80" alt="Ruvue"></p>

# Ruvue

**Build reactive native apps with Rust, Vue-style templates and CSS.**

<sub>Implemented by OpenAI Codex.</sub>

Ruvue is a Rust-first UI framework. Describe a view in an `.rv` file, change application state in Rust and let Ruvue update the bindings. [Ruvis](https://github.com/zz-ai-creator/Ruvis) renders the window directly, without a WebView.

**Pure Rust needs no JavaScript engine.** You can also write components in TypeScript or JavaScript and mix them with Rust in the same project.

[简体中文](README.zh-CN.md) · [Quick start](#quick-start) · [Examples](examples/README.md) · [VS Code](#vs-code) · [Architecture](#architecture) · [Docs](docs/README.md) · [Roadmap](#roadmap)

[![Pulse in dark mode with listening trends, daily streams and device shares](docs/media/dashboard-dark.png)](examples/dashboard/App.rv)

**Pulse Dashboard** · Rust + daisyUI · [Source](examples/dashboard/App.rv) · [Reproduce the cover](examples/dashboard/showcase.json) · [Light and narrow layouts](examples/README.md#pulse-dashboard)

## Why Ruvue?

**[Drive the UI with state](docs/guide/templates.md).** Click a weekday in Pulse. The Rust action `choose` updates `selected`. The chart highlights the corresponding bar and `{{ detail }}` shows that day’s streams, hours and saves.

**Edit a running window.** With `--watch`, compatible template and CSS changes preserve component state and skip Rust compilation, linking and process restart. If an edit is rejected, the previous view stays usable while you fix it.

| What you need | What you can use today |
|---|---|
| Reusable components | Use Rust structs and methods with [typed props, models, slots and events](docs/guide/components.md). Share components across Cargo packages. |
| Native interaction | Build [editable forms](docs/guide/testing.md) with selection, keyboard focus, accessible labels and modal dialogs. |
| Custom graphics | Use [`canvas`, `drawing` and `surface`](docs/guide/graphics.md) for immediate drawing, retained objects with hit testing, or frames from an external renderer. |
| Styling | Combine scoped CSS, shared stylesheets and [CSS libraries](docs/compatibility/libraries.md). |
| Automation and AI tools | Query [CLI capabilities](docs/guide/tooling.md), read JSON diagnostics and replay interactions with assertions on focus, values and screenshots. |

## Quick start

[Install Ruvue 0.2 and build with Cargo](docs/guide/install.md) · [CLI on crates.io](https://crates.io/crates/ruvue-cli/0.2.0) · [Rust API](https://docs.rs/ruvue/0.2.0/ruvue/)

From the repository root, with stable Rust, Cargo and a desktop linker installed, run Pulse. The first launch may download dependencies and build the native host. [Setup and troubleshooting](docs/guide/start.md)

```sh
cargo build --locked -p ruvue-cli
target/debug/ruvue run examples/dashboard/App.rv --watch
```

Click **Dark theme**, then **Previous week** to reproduce the cover. Select a weekday to inspect daily figures and narrow the window to see the cards reflow. Pulse uses two weeks of sample data.

To start your own Rust project, add `target/debug` to `PATH` using its absolute path, then run these commands.

```sh
ruvue new Desk
cd Desk
ruvue run --watch
```

## Single-file components

An `.rv` file combines a template, script and styles. Start with `<script lang="rust">` or choose `<script setup lang="ts">` or JavaScript. [Compare Rust and TypeScript](examples/README.md#component-syntax) · [Templates and reactivity](docs/guide/templates.md)

**Mixed mode.** A [TypeScript parent](apps/cli/tests/fixtures/rust/mixed/App.rv) passes a label to a [Rust editor](apps/cli/tests/fixtures/rust/mixed/ClearField.rv). When the user clicks Clear, the editor emits the previous value and the parent displays it. [Supported script features](docs/guide/scripts.md)

## CSS libraries

Try [Tailwind CSS](https://tailwindcss.com/) for layout and spacing and [daisyUI](https://daisyui.com/) for themes and component styles. Load local CSS with `<style src="./app.css"></style>`. Ruvue supports a subset of HTML and CSS. See the [six-library comparison and known differences](docs/compatibility/libraries.md).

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
<summary>Browse all 70 documented elements</summary>

| Group | Elements |
|---|---|
| Window and layout | [`window`](docs/reference/elements.md#window) [`div`](docs/reference/elements.md#div) [`section`](docs/reference/elements.md#section) [`article`](docs/reference/elements.md#article) [`header`](docs/reference/elements.md#header) [`footer`](docs/reference/elements.md#footer) [`main`](docs/reference/elements.md#main) [`aside`](docs/reference/elements.md#aside) [`figure`](docs/reference/elements.md#figure) [`figcaption`](docs/reference/elements.md#figcaption) [`blockquote`](docs/reference/elements.md#blockquote) [`address`](docs/reference/elements.md#address) [`hgroup`](docs/reference/elements.md#hgroup) [`dl`](docs/reference/elements.md#dl) [`dt`](docs/reference/elements.md#dt) [`dd`](docs/reference/elements.md#dd) [`search`](docs/reference/elements.md#search) [`ul`](docs/reference/elements.md#ul) [`ol`](docs/reference/elements.md#ol) [`li`](docs/reference/elements.md#li) |
| Text and navigation | [`nav`](docs/reference/elements.md#nav) [`a`](docs/reference/elements.md#a) [`text`](docs/reference/elements.md#text) [`span`](docs/reference/elements.md#span) [`strong`](docs/reference/elements.md#strong) [`b`](docs/reference/elements.md#b) [`em`](docs/reference/elements.md#em) [`i`](docs/reference/elements.md#i) [`u`](docs/reference/elements.md#u) [`ins`](docs/reference/elements.md#ins) [`small`](docs/reference/elements.md#small) [`mark`](docs/reference/elements.md#mark) [`code`](docs/reference/elements.md#code) [`kbd`](docs/reference/elements.md#kbd) [`samp`](docs/reference/elements.md#samp) [`var`](docs/reference/elements.md#var) [`cite`](docs/reference/elements.md#cite) [`abbr`](docs/reference/elements.md#abbr) [`time`](docs/reference/elements.md#time) [`data`](docs/reference/elements.md#data) [`dfn`](docs/reference/elements.md#dfn) [`p`](docs/reference/elements.md#p) [`br`](docs/reference/elements.md#br) [`hr`](docs/reference/elements.md#hr) [`h1`](docs/reference/elements.md#h1) [`h2`](docs/reference/elements.md#h2) [`h3`](docs/reference/elements.md#h3) [`h4`](docs/reference/elements.md#h4) [`h5`](docs/reference/elements.md#h5) [`h6`](docs/reference/elements.md#h6) |
| Forms and state | [`form`](docs/reference/elements.md#form) [`label`](docs/reference/elements.md#label) [`input`](docs/reference/elements.md#input) [`textarea`](docs/reference/elements.md#textarea) [`button`](docs/reference/elements.md#button) [`switch`](docs/reference/elements.md#switch) [`select`](docs/reference/elements.md#select) [`option`](docs/reference/elements.md#option) [`progress`](docs/reference/elements.md#progress) [`fieldset`](docs/reference/elements.md#fieldset) [`legend`](docs/reference/elements.md#legend) [`output`](docs/reference/elements.md#output) [`details`](docs/reference/elements.md#details) [`summary`](docs/reference/elements.md#summary) |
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

[Ruvis](https://github.com/zz-ai-creator/Ruvis) powers native rendering.

[Contributing](AGENTS.md) · [Documentation archive](docs/archive.md) · [MITNC-1.0 license](LICENSE) · [Distribution](docs/licensing.md)
