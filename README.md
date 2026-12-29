<p align="center"><img src="docs/media/icon.svg" width="80" height="80" alt="Ruvue"></p>

# Ruvue

**Build reactive native apps with Rust, Vue-style templates and CSS.**

<sub>Implemented by OpenAI Codex.</sub>

> [!TIP]
> **Build desktop apps with native Rust or TypeScript scripts, or mix both kinds of components in one project.**
>
> **Rufluent** is a native Ruvue component library written in **Rust** that aims to reproduce the look and behavior of **Fluent UI React v9** in native windows. For buttons and text inputs, that means comparing typography, spacing, corner radii and theme colors as well as hover, pressed, keyboard focus and disabled states.
>
> **Prefer plain CSS?** Try [daisyUI](examples/css-gallery/Daisy.rv) or [Tailwind CSS](examples/css-gallery/Tailwind.rv). In [Pulse](examples/dashboard/App.rv), Rust handles the interactions and local daisyUI stylesheets provide themes, buttons and badges. No JavaScript engine is needed to run it.
>
> [Choose components and styles →](#components-and-styles)

Ruvue is a Rust-first UI framework. Describe a view in an `.rv` file, change application state in Rust and let Ruvue update the bindings. [Ruvis](https://github.com/zz-ai-creator/Ruvis) renders the window directly, without a WebView.

**Native Rust** components compile to machine code. A pure Rust app needs no JavaScript engine. **TypeScript** components use erasable type syntax and run on QuickJS or V8. Both paths share Vue-style templates, CSS and native rendering. JavaScript is also supported.

[简体中文](README.zh-CN.md) · [Quick start](#quick-start) · [Examples](examples/README.md) · [VS Code](#vs-code) · [Architecture](#architecture) · [Docs](docs/README.md) · [Components and styles](#components-and-styles)

[![Pulse in dark mode with listening trends, daily streams and device shares](docs/media/dashboard-dark.png)](examples/dashboard/App.rv)

**Pulse Dashboard** · Rust + daisyUI · [Source](examples/dashboard/App.rv) · [Reproduce the cover](examples/dashboard/showcase.json) · [Light and narrow layouts](examples/README.md#pulse-dashboard)

## Why Ruvue?

**[Drive the UI with state](docs/guide/templates.md).** Click a weekday in Pulse. The Rust action `choose` updates `selected`. The chart highlights the corresponding bar and `{{ detail }}` shows that day’s streams, hours and saves.

**Edit a running window.** With `--watch`, compatible template and CSS changes preserve component state and skip Rust compilation, linking and process restart. If an edit is rejected, the previous view stays usable while you fix it.

| What you need | What you can use today |
|---|---|
| Reusable components | Use Rust structs and methods with [typed props, models, slots and events](docs/guide/components.md). Share components across Cargo packages. |
| Native interaction | Build [editable forms](docs/guide/testing.md) with selection, keyboard focus, accessible labels and modal dialogs. |
| Events and Web APIs | Handle [capture, bubbling and cancellation](docs/reference/events.md). Use the [host API](docs/guide/script-host.md) to query elements, move focus and read layout. |
| Custom graphics | Use [`canvas`, `drawing` and `surface`](docs/guide/graphics.md) for immediate drawing, retained objects with hit testing, or frames from an external renderer. |
| Styling | Combine scoped CSS, shared stylesheets and [CSS libraries](docs/compatibility/libraries.md). |
| Automation and AI tools | Query [CLI capabilities](docs/guide/tooling.md), read JSON diagnostics and replay interactions with assertions on focus, values and screenshots. |

## Quick start

[Install Ruvue 0.2 and build with Cargo](docs/guide/install.md) · [CLI on crates.io](https://crates.io/crates/ruvue-cli/0.2.0) · [Rust API](https://docs.rs/ruvue/0.2.0/ruvue/)

This development checkout uses the bundled Ruvis snapshot in `vendor/ruvis` with external ICU data on Windows. Keep the generated `icudtl.dat` beside the executable. The CLI checks its source fingerprint before generating a host. This snapshot has no published package equivalent.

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

**Event handlers.** A method reference such as `@click="save"` receives the event. Write `@click="save()"` to call a zero-argument action. A declared component event delivers its arguments to the direct parent.

**Mixed mode.** A [TypeScript parent](apps/cli/tests/fixtures/rust/mixed/App.rv) passes a label to a [Rust editor](apps/cli/tests/fixtures/rust/mixed/ClearField.rv). When the user clicks Clear, the editor emits the previous value and the parent displays it. [Supported script features](docs/guide/scripts.md)

## CSS libraries

**[daisyUI](https://daisyui.com/)** gives a button its appearance with `class="btn btn-primary"`. [Pulse](examples/dashboard/App.rv) imports the light and dark themes plus the button and badge styles. Change the theme while the app runs and the selected week and day stay in place.

**[Tailwind CSS](https://tailwindcss.com/)** lets you style a button with utilities such as `px-4 py-2 rounded-lg bg-blue-600 text-white`. Run the Tailwind CLI to generate CSS from the classes in your templates. Rebuild the stylesheet when you add new utilities.

Load the resulting local file with `<style src="./app.css"></style>`. Ruvue renders the supported CSS subset natively. [Prepare the CSS gallery](examples/css-gallery/README.md) · [Compare six libraries with Chrome](docs/compatibility/libraries.md)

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
<summary>Browse all 76 documented elements</summary>

| Group | Elements |
|---|---|
| Window and layout | [`window`](docs/reference/elements.md#window) [`div`](docs/reference/elements.md#div) [`section`](docs/reference/elements.md#section) [`article`](docs/reference/elements.md#article) [`header`](docs/reference/elements.md#header) [`footer`](docs/reference/elements.md#footer) [`main`](docs/reference/elements.md#main) [`aside`](docs/reference/elements.md#aside) [`figure`](docs/reference/elements.md#figure) [`figcaption`](docs/reference/elements.md#figcaption) [`blockquote`](docs/reference/elements.md#blockquote) [`address`](docs/reference/elements.md#address) [`hgroup`](docs/reference/elements.md#hgroup) [`dl`](docs/reference/elements.md#dl) [`dt`](docs/reference/elements.md#dt) [`dd`](docs/reference/elements.md#dd) [`search`](docs/reference/elements.md#search) [`ul`](docs/reference/elements.md#ul) [`ol`](docs/reference/elements.md#ol) [`li`](docs/reference/elements.md#li) |
| Text and navigation | [`nav`](docs/reference/elements.md#nav) [`a`](docs/reference/elements.md#a) [`text`](docs/reference/elements.md#text) [`span`](docs/reference/elements.md#span) [`strong`](docs/reference/elements.md#strong) [`b`](docs/reference/elements.md#b) [`em`](docs/reference/elements.md#em) [`i`](docs/reference/elements.md#i) [`u`](docs/reference/elements.md#u) [`ins`](docs/reference/elements.md#ins) [`small`](docs/reference/elements.md#small) [`mark`](docs/reference/elements.md#mark) [`code`](docs/reference/elements.md#code) [`kbd`](docs/reference/elements.md#kbd) [`samp`](docs/reference/elements.md#samp) [`var`](docs/reference/elements.md#var) [`cite`](docs/reference/elements.md#cite) [`abbr`](docs/reference/elements.md#abbr) [`time`](docs/reference/elements.md#time) [`data`](docs/reference/elements.md#data) [`dfn`](docs/reference/elements.md#dfn) [`p`](docs/reference/elements.md#p) [`br`](docs/reference/elements.md#br) [`hr`](docs/reference/elements.md#hr) [`h1`](docs/reference/elements.md#h1) [`h2`](docs/reference/elements.md#h2) [`h3`](docs/reference/elements.md#h3) [`h4`](docs/reference/elements.md#h4) [`h5`](docs/reference/elements.md#h5) [`h6`](docs/reference/elements.md#h6) |
| Tables | [`table`](docs/reference/elements.md#table) [`thead`](docs/reference/elements.md#thead) [`tbody`](docs/reference/elements.md#tbody) [`tr`](docs/reference/elements.md#tr) [`th`](docs/reference/elements.md#th) [`td`](docs/reference/elements.md#td) |
| Forms and state | [`form`](docs/reference/elements.md#form) [`label`](docs/reference/elements.md#label) [`input`](docs/reference/elements.md#input) [`textarea`](docs/reference/elements.md#textarea) [`button`](docs/reference/elements.md#button) [`switch`](docs/reference/elements.md#switch) [`select`](docs/reference/elements.md#select) [`option`](docs/reference/elements.md#option) [`progress`](docs/reference/elements.md#progress) [`fieldset`](docs/reference/elements.md#fieldset) [`legend`](docs/reference/elements.md#legend) [`output`](docs/reference/elements.md#output) [`details`](docs/reference/elements.md#details) [`summary`](docs/reference/elements.md#summary) |
| Overlays and graphics | [`dialog`](docs/reference/elements.md#dialog) [`img`](docs/reference/elements.md#img) [`svg`](docs/reference/elements.md#svg) [`canvas`](docs/reference/elements.md#canvas) [`drawing`](docs/reference/elements.md#drawing) [`surface`](docs/reference/elements.md#surface) |

</details>

Desktop builds use `--renderer software` by default. On **Windows**, `--renderer gpu` requests acceleration from Ruvis, which selects the graphics backend and device. See [platform evidence and performance](docs/guide/platforms.md) for the test conditions. This report covers Windows only.

## Components and styles

| What you want to build | Where to start |
|---|---|
| A Fluent-style form | Combine Rufluent components such as `RButton` and `RInput` for consistent styling and interaction feedback modeled on Fluent UI React v9. |
| A dashboard with light and dark themes | Start with [daisyUI buttons and badges](examples/css-gallery/Daisy.rv), then see how [Pulse](examples/dashboard/App.rv) switches themes. |
| A custom layout with utility classes | Compare spacing, colors and disabled states in the [Tailwind CSS example](examples/css-gallery/Tailwind.rv). |
| Your own component library | Combine [typed components](docs/guide/components.md), [shared styles](docs/stylesheets.md) and [Cargo packages](docs/source-packages.md). |

## Ecosystem and license

[Ruvis](https://github.com/zz-ai-creator/Ruvis) powers native rendering.

[Contributing](AGENTS.md) · [Document index](docs/archive.md) · [MITNC-1.0 license](LICENSE) · [Distribution](docs/licensing.md)
