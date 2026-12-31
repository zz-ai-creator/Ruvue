# Native Rust views

[简体中文](native-views.zh-CN.md) · [Counter and Cargo applications](cargo-apps.md) · [Architecture](rust-first.md)

Use `.rv` for new components. The same parser reads `.vue` and existing `.ruvue` files. Within a directory, automatic entry and sibling Rust component lookup tries `.rv`, `.vue`, then `.ruvue`. Explicit paths must match the actual file. Update paths in imports, manifests and export tables when renaming. Keep `[package.metadata.ruvue]`, `ruvue.json`, the `ruvue` command and generated `.rvui` view documents.

## Release builds

`ruvue build --release` compiles Rust view templates, styles and the typed binding plan into the application. The executable needs no RVUI file. Mixed components still require their selected JavaScript engine. The CLI reports `execution = static-rust`. Use `--dynamic-view` with Release to package an external RVUI beside the CLI executable. Keep the pair together. Development builds and `run --watch` retain the document path.

For Rust views, explicit `--dynamic-view` builds and ordinary `prepare` write RVUI v11. Regenerate the document and host together for any older format. Inspect the `view` field of `ruvue emit --release --dynamic-view --json` for debugging. Watch updates still use JSON.

With `ruvue::prepared!()`, run `ruvue prepare` before Cargo. Builds with debug assertions read the development document. Standard `cargo build --release` includes only the static source. New projects can select `--features dynamic-view` to read the prepared document from the project's target directory. For a release-only build directory, `ruvue prepare --release` writes a standalone `target/ruvue/app.rs`. Run ordinary `prepare` again before returning to development. For the `compile_rust()` build script, Release defaults to static and `RUVUE_DYNAMIC_VIEW=1` opts into the embedded document.

Windows CLI desktop releases and new Cargo starters use the GUI subsystem. Select `--console` or Cargo `--features console` for terminal output. Existing Cargo entry points are user-owned. Add the following crate attribute before `ruvue::prepared!()` and declare empty `console` and `dynamic-view` features in Cargo.toml.

```rust
#![cfg_attr(all(windows, not(debug_assertions), not(feature = "console")), windows_subsystem = "windows")]
```

The default release keeps Cargo's speed and unwind settings. For size, use `ruvue build --size` or `cargo build --release --config /path/to/Ruvue/apps/cli/size-profile.toml`. The [profile](../apps/cli/size-profile.toml) selects s, fat LTO, one codegen unit and panic abort. A panic terminates the process. Task panic recovery, stack unwinding and destructor cleanup on panic are unavailable. Ordinary Result errors are unaffected. Measure the cost on your workload.

### Windows MSVC runtime

Installers can keep Cargo defaults (normally dynamic CRT) with `ruvue build --release`. For portable apps use `ruvue build --release --static-crt` or `ruvue build --size --static-crt`. CRT linkage is independent of UI compilation, `--console` and size optimization. The CLI selects its own MSVC triple and a separate cache. It appends the feature after Cargo resolves rustflags for target crates. It chains an existing environment `RUSTC_WRAPPER`. Set that variable explicitly if your wrapper is configured only in a Cargo file. Check direct imports with `dumpbin /dependents`. Third-party DLLs can still require additional runtimes.

In a Cargo application append `-Ctarget-feature=+crt-static` to the active flags. For x64 with no other flags run the following command.

```powershell
cargo build --release --target x86_64-pc-windows-msvc --config 'target.x86_64-pc-windows-msvc.rustflags=["-Ctarget-feature=+crt-static"]'
```

Set `RUVUE_STARTUP_TRACE` to a writable file path for one desktop launch. The trace records nanoseconds from generated main, the first callback and the first presented frame with mounted state. Layout computation is a duration. Dynamic views also record document read, parse and decode times.

## Run the example

Use a matching CLI and configure Ruvis as described in the [CLI guide](cli.md). Run these commands at the repository root.

```sh
ruvue check examples/rust-tasks/App.rv --json
ruvue test examples/rust-tasks/App.rv --scenario examples/rust-tasks/test.json --json
ruvue run examples/rust-tasks/App.rv --watch
```

Add two tasks. Change `First` to `Top` in [App.rv](../examples/rust-tasks/App.rv), then edit the gap in [Entry.rv](../examples/rust-tasks/Entry.rv). Saving updates the text and spacing while retaining both tasks. Reverse the list and finish or remove a task by its original identity.

## Templates and behavior

```vue
<Entry v-model="draft" :label="form.label" @submit="add">
  <template #heading><text>{{ form.label }} ({{ tasks.length }})</text></template>
  <text v-if="draft !== ''">Draft {{ draft }}</text>
</Entry>
<div v-for="(task, index) in tasks" :key="task.id">
  <text>{{ index + 1 }}. {{ task.title }}</text>
  <button @click="remove(task.id)">Remove {{ task.title }}</button>
</div>
```

- Write ordinary Rust in `<script lang="rust">` or use `src="./state.rs"`. Initialize state with `fn init() -> State` or `Default`. Bind `i32`, `bool`, `String`, fields of local structs and read-only getters. Keep complex logic in Rust.
- Templates support a subset of Vue expressions. Use interpolation, attribute bindings, object class and style bindings, conditional branches, `v-show`, boolean short-circuiting, same-type comparisons, integer operations, string concatenation and ternaries. Conditions require booleans. Integer division truncates towards zero. Arbitrary JS, assignments and function calls in display expressions are unsupported. Event handlers can call registered actions with typed arguments and use `$event` for a payload.
- Nest `v-for` over scalar or record vectors, vector fields on a row, or integer ranges. Use a stable nonempty string or integer key unique among siblings. Index keys are rejected. Guard `tasks[0].title` with `v-if="tasks.length > 0"`. Child state and writes follow keys on reorder. Key fields cannot be edited via two-way bindings.
- Bind text inputs and textareas to strings, checkboxes and switches to booleans. Radios accept a literal string `value` or a dynamic `:value` of type `String` or `i32` matching the writable model. For controlled text, use `:value="label" @input="edit($event.target.value)"`. The method receives a string. To handle the InputEvent itself, use `@input="edit"` and accept `InputEvent` in Rust. The native `change` event reports commitment separately.
- Import siblings with `use crate::views::Entry;`. Explicit aliases work. Declare read-only inputs in `struct Props` and the default writable binding in `struct Models { model_value: String }`. An action returning `Emit::Submit(title)` notifies the parent's `@submit` listener. Default and named slot bindings run in the caller's scope. Instances have independent state. Unmounting and mounting again initializes a new instance.
- `ruvue new` defaults to Rust. A pure Rust tree runs without a VM and can use local components and prepared Rust libraries. Choose `--lang ts` or `--lang js` to create a script project.
- Rust parents can import a TS/JS sibling with `use crate::views::Counter;`. Script parents can import a prepared Rust library component with `import { ClearField } from "kit"`. Select `--engine quickjs` or `--engine v8` for a mixed tree. Check `behavior` and `requiresVm` in the output of `check --json`. The native engine rejects trees with script dependencies.
- Mixed trees support scalar props, models, events and read-only component snapshots. The full Vue runtime and ref collections remain unsupported. See `rustView.scriptAdapter` in `ruvue capabilities --json`.

## Rust component packages

In a library package, add a direct `ruvue-runtime` dependency matching the host. Declare `[package.metadata.ruvue.components]` with entries such as `Counter = "src/Widget.rv"`. An existing static `src/index.ts` export table can coexist with these entries. Each public name must be unique. Add `include!("../ruvue-generated/views.rs");` at the root of `src/lib.rs`. Run `ruvue prepare` in the library and ship the generated Rust module and component sources with the package. Repeat preparation after changing Rust or the registered component set.

In the application add a direct Cargo dependency named `kit`, then write `use kit::views::Counter as Editor;` and use `<Editor/>`. The application links factories compiled by the library. Library-local `crate::` paths, features and dependencies retain their original meaning. Keep `views` reserved at crate root. See [the two-package test](../tools/check-rust-library.py).

## Rust component references

The [parent](../apps/cli/tests/fixtures/rust/refs/App.rv) uses `<Counter ref="counter"/>` with `struct Refs { counter: Option<Snapshot> }`. Its local snapshot record must match the named scalar fields of the [child](../apps/cli/tests/fixtures/rust/refs/Counter.rv) record `Exposed`. Only the read-only `fn expose(&self) -> Exposed` publishes values.

Read the last committed snapshot through `&Refs`. Initial evaluation sees `None`. References publish before mounted hooks and changes schedule another evaluation. Hiding preserves a reference, removal clears it and remount reads the new instance. Names are unique per owner. Repeated children require a row-local owner at the same loop depth. Arrays of references, mutable borrows and element commands are outside this contract.

## Read-only Rust context

In the [example](../apps/cli/tests/fixtures/rust/context/App.rv), an ancestor defines `fn provide_tone(&self) -> i32` and a descendant declares `struct Inject { tone: i32 }`. Bind `tone` in the template or accept `&Inject` in getters, actions and hooks. A free provider function may take `&Props`. The application root cannot require injection.

[Optional injection](../tools/events/OptionalInject.rv) uses `struct Inject { field_required: Option<bool> }`. The nearest rendering ancestor providing `provide_field_required` wins, including a provider around a slot. No provider yields `None`. A type mismatch remains an error. Use `props.required.or(ctx.field_required).unwrap_or(false)` to preserve an explicit `false` override.

The compiler resolves each scalar by Rust field name against the nearest rendering ancestor, including slot hosts. Missing providers and incompatible types are errors at the component use site. Slot expressions retain their lexical owner. Updates participate in incremental evaluation. Service objects and commands are outside this contract.

## Rust lifecycle

Declare only the callbacks you need. See the [parent](../apps/cli/tests/fixtures/rust/lifecycle/App.rv) and [child](../apps/cli/tests/fixtures/rust/lifecycle/Panel.rv) fixtures. These names are reserved and cannot be invoked as template actions.

```rust
fn mounted(s: &mut State, p: &Props) { s.title = p.name.clone(); }
fn props_changed(s: &mut State, p: &Props) { s.title = p.name.clone(); }
fn unmounted(s: &mut State) { s.title.clear(); }
```

Methods on `State` can use `&mut self`. Callbacks return `()` and may read `&Props` and `&Models`. The first two may also take `&mut Tasks<State>`. After the UI synchronizes the view, the worker calls `mounted` child first. Changed parent inputs trigger one `props_changed` per committed batch. Writes project again, with a limit of 64 consecutive callback rounds. `v-show` preserves instances and clocks. Removing an instance cancels its tasks before `unmounted`. Rejected reloads do not mount provisional instances. Custom Worker hosts must call `commit_view()` after successful UI synchronization and consume the next projection when it returns true.

## Controlled models and editor history

`rustAbi` version 1 records Rust input and event argument types by public name. `f32` and `f64` are distinct and must be finite. Arithmetic uses equal operand types. Nonintegral literals in templates use `f64`, and integers use `i32`. To bind an `f32`, use a field or typed Rust getter. See the [floating-point fixture](../apps/cli/tests/fixtures/rust/float-ports/App.rv).

Use ASCII snake case for Rust inputs and Pascal case for event variants. Callers can bind `file_name` as `fileName` or `file-name` and listen for `URLChanged` with `@urlChanged` or `@url-changed`. The component API publishes lower camel case names and keeps original identifiers in `rustNames`. Collisions fail compilation. See [component calls with a named slot](../apps/cli/tests/fixtures/rust/public-names/App.rv).

Use `Option<bool>`, `Option<i32>`, `Option<f32>`, `Option<f64>` or `Option<String>` in `Props` and `Models`. Omission passes `None` to Rust. Zero values remain `Some`. With an omitted model, updates stay local and an optional `@update:checked` observer still runs. A direct template read uses the type's default value when absent. For custom defaults or presence checks, write a Rust getter accepting `&Props` or `&Models`. See the [optional input fixture](../apps/cli/tests/fixtures/rust/optional/Choice.rv).

For a child with `struct Models { model_value: String }`, use `<Field v-model="title" />` for direct assignment. To let a parent action accept, transform or decline each request, bind the value and its update listener together.

```vue
<Field :model-value="title" @update:modelValue="request" @change="changed" />
```

A child with `<input v-model="model_value" />` sends an update automatically. To send an ordered sequence, use `<input :value="model_value" @input="edit($event.target.value)" />` and return ordinary Rust values.

```rust
struct Models { model_value: String }
enum Emit { UpdateModelValue(String), Change(String) }

fn edit(value: String) -> Vec<Emit> {
    vec![Emit::UpdateModelValue(value.clone()), Emit::Change(value)]
}
```

Even if the parent declines the update, `changed` receives the requested value. A direct `v-model` updates its target before notifying an optional update listener. A bound value alone initializes local state. Changing that value replaces local edits. Updating unrelated props preserves them. A named field such as `checked: bool` supports `v-model:checked` or `:checked` with `@update:checked`. An update takes one matching scalar.

Use `:value.prop` on a text input or textarea to assign the DOM value explicitly after input listeners have run. A different value places the caret at the end. Echoes keep the current selection. Preedit remains local. Use `:value` or `v-model` for native reconciliation.

When a non-composing keydown handler changes a directly bound scalar, the editor publishes the changed value and bound numeric ARIA state before the default key action. Row-local bindings use the normal update cycle.

The native renderer supports one to four percentage offsets or zeros in `clip-path: inset()`. Renderers with `clip-inset` also support px and mixed expressions such as `inset(calc(100% - 2px) 0 0)`. Percentages use the local border box before transforms and follow resizes. When opposite sides consume the box, the empty clip suppresses drawing and pointer hits for the subtree while preserving layout and keyboard navigation. Use `clip-path: none` to remove the clip. Rounded insets are unsupported.

The running editor preserves normal history when confirmed. Corrections map the selection to grapheme boundaries. Rejection restores the selection and both history stacks from before the local batch. A different external value starts a fresh history when there is no pending edit. IME preedit stays local. See the [working fixture](../apps/cli/tests/fixtures/rust/controlled/App.rv).

## Rust component roots

The [binding fixture](../apps/cli/tests/fixtures/rust/bindings/App.rv) uses Rust for both parent and child scripts. It includes these bindings.

```vue
<Panel :hidden="locked" v-show="visible" class="outer" :class="{ large: wide }"
       :style="{ color: wide ? '#316293' : '#26384a' }" />
<Action :aria-label="status + ' button'" :disabled="locked" id="trigger"
        style="height: 36px" :style="{ width: width + 'px' }" @click="resize()" />
<input v-for="item in options" :key="item.id" type="radio" :aria-label="item.name"
       v-model="selected" :value="item.id" :disabled="item.locked" @change="record(item.id)"/>
```

- Expressions on the component use the caller's scope, including the current row. Declared inputs, models and events go to `Props`, `Models` and `Emit` first. Remaining supported attributes reach the single root element. Check `rustView.componentRoot` in `ruvue capabilities --json` for the allowlist. Each attribute or listener must still be valid on the underlying element.
- Classes and styles combine with the root's own styles. The caller can override ordinary attributes and add inline styles. When both sides have `v-show`, both conditions must hold. Hiding keeps the instance and its local state. Use `v-if` to unmount it.
- A native listener on the root runs before a fallthrough listener in the same phase. Calling stopImmediatePropagation() skips later listeners. Declaring the name in Emit consumes it at the component boundary. Unknown attributes, wrong types and unsupported `@update:*` listeners produce diagnostics during view compilation.
- Radios group by model owner. A loop can create the options for one model. In nested lists each outer row can own its own `group.picked`. Keyboard navigation and writes stay within that group even when several groups use the same values. A selection writes the model before calling `@change` with the typed value.

## Nested loops and template limits

Place the fragment below inside a layout container. The [working fixture](../apps/cli/tests/fixtures/rust/nested/App.rv) declares `Vec<Group>` and `Group.items: Vec<Item>`. Both aliases and indices are available in the inner loop. Item IDs can repeat across groups. Edits resolve the current record using its ancestor keys, including after a reorder.

```vue
<template v-for="(group, g) of groups" :key="group.id">
  <text v-text="group.id + ' (' + group.items.length + ')'" />
  <template v-if="group.open">
    <div v-for="(item, i) in group.items" :key="item.id">
      <input :aria-label="'Edit ' + group.id + item.id" v-model="item.title" />
      <button @click="pick(group.id, item.id, g, i)">Pick {{ item.title }}</button>
    </div>
  </template>
</template>
```

| Syntax | Rust template support |
| --- | --- |
| `<template v-if>`, `v-else-if`, `v-else`, `<template v-for>` | Multiple element children appear in iteration order directly under their physical parent. The fragment creates no layout box. Nest branches and loops to combine them. |
| `v-for="(n, i) in count"` | Accepts `in` or `of`. Ranges start at 1 and indices start at 0. Use `:key="n"`. To bound allocations, each numeric range declaration allows up to 65,536 rows in total per update. Negative counts fail. |
| `v-text` and interpolation | Use `v-text` on an empty text-bearing element. Supports template literals, concatenating strings with integers and booleans, UTF-16 string `.length` and nested vector indexing. Guard indices that may be out of bounds. |
| `:disabled`, `v-bind="{ disabled }"`, `v-on="{ click: () => save() }"` | Same-name shorthand and static-key object literals. |
| `:class="[tone, { bold: wide }]"` | Strings, boolean objects, arrays and conditionals can be combined. A string field selects whitespace-separated tokens among applicable classes in scope. Explicit classes still undergo style validation. Use explicit objects to stay within eight local class conditions per node. |
| `<template #hint>`, `<template v-slot:hint>`, `$slots.hint` | Static slot presence at the call site, with named and default content. [Read-only slot data](guide/components.md) supports flat destructuring. Dynamic slot names are unsupported. |

Remaining gaps include unkeyed loops, object iteration, destructuring, dynamic directive arguments other than supported event listeners, model modifiers other than text `.lazy`, `v-once`, `v-pre`, `v-memo`, element refs, dynamic components and built-in transition components. The native renderer has no HTML target for `v-html`. Expressions exclude optional chaining, nullish coalescing, arbitrary method calls and inline assignment. Use Rust getters, named actions, or `:value` with `@input` for application logic.

Rust `@click="record"` passes the active event to a method that accepts it. Write `@click="resize()"` for an action with no template arguments and `@change="record(item.id)"` to pass row data. Declared component events use their own payloads. `.stop`, `.prevent` and `.self` run in source order. `.capture` selects capture. Do not combine `.passive` with `.prevent`. See the [event contract](reference/events.md) and [activation example](../tools/events/Activation.rv).

## What happens on save

Development `run --watch` and `preview --watch` monitor discovered sources and public package indexes. With a stable native host, edits to templates, expressions, event bindings, uses of registered components and CSS regenerate the view document. Give repeated siblings distinct static `key` values for reuse. Stable controls retain their native state where supported. Removal, ambiguity and incompatible changes can reset it.

For a Cargo package with an existing script entry, run `ruvue run --manifest-path ./Cargo.toml --engine quickjs --watch` or `ruvue preview --manifest-path ./Cargo.toml --engine v8 --watch`. A standalone `App.rv` can replace the manifest argument. No Rust wrapper is required. This is a CLI development session. Ordinary `cargo run` and `ruvue::prepared!()` do not start a watcher. Omit `--watch` to retain the existing script frontend. An unsupported native-view construct is a diagnostic. The CLI will not silently switch runtimes or launch another host. Editing root setup reinitializes root state. Template and external CSS edits preserve compatible state.

Mixed Rust views on QuickJS and V8 also reload JS and erasable TS setup bodies, helper imports and named re-exports. For example, start `ruvue run apps/cli/tests/fixtures/rust/mixed/reverse/App.rv --engine quickjs --watch`, click First and change `count.value++` to `count.value += 5` in Counter.rv. Each changed Counter starts at zero. Clicking First now adds five. The Rust parent keeps its state. Consumers of a replaced script context also remount. Matching executable tokens and contracts keep the existing closure. A script contract and its template can change together within the same registered module table.

Syntax, setup and trial projection failures retain the previous view for correction. The VM is shared by trusted code. Avoid irreversible effects in setup, including global writes and native I/O. The transaction cannot undo those effects. Pure JS and erasable TS setup entries can opt into the same Rust view protocol. Release builds and prepared binaries have no watch receiver. Changes to the registered native host, Cargo graph, component table or selected engine require an explicit rebuild.

Re-run the command after changing Rust implementations, signatures or imports. Cargo rebuilds affected compilation units and may relink the application. For projects using `ruvue::prepared!()`, run `ruvue prepare` after each edit before running Cargo. Cargo alone uses the previous preparation.

Each document is limited to 128 MiB. The previous session limits of 256 updates and 128 MiB cumulative input have been removed. Old documents can be released. Interned symbols have a separate budget.

## Native incremental updates

Actions still take ordinary `&mut State`. The runtime invalidates the owning instance after an opaque action. Direct field bindings can identify a narrower change. Children receive new parameters when inputs change or a model requires correction. Unaffected instances keep their projections, private state and event routes. Keep getters pure and express dependencies through state and parameters. A getter may be skipped.

Lists use stable keys to compare publications. The UI receives the final changes for a batch of events. Independent flat repeats can narrow planning to changed and interacting rows. Nested loops, ID references, structural selectors and inherited style changes may require broader planning. A smaller full snapshot takes precedence over a delta. An ordinary Rust action can mutate an arbitrary part of a vector, so the runtime may still read and compare the entire vector.

## Instance tasks and timers

Run `ruvue run examples/rust-jobs/App.rv`. Declare `&mut Tasks<State>` in an action, or `&mut Tasks<Self>` in a method. The host supplies this parameter and brings `Tasks`, `TaskError` and `Cancellation` into scope. Call `@click="convert()"` without passing the injected arguments.

```rust
fn convert(state: &mut State, tasks: &mut Tasks<State>) {
    let message = state.message.clone();
    state.result = "working".into();
    let request = tasks.latest("convert", Some(5000),
        move |_| message.to_uppercase(),
        |s, value| s.result = value.unwrap_or_else(|_| "failed".into()));
    if request.is_err() {
        state.result = "busy".into();
    }
}
```

- `latest(key, timeout, job, apply)` cancels prior work under that key. `ordered` runs jobs concurrently and applies their results in submission order per key. Use a separate static string key for each policy in an instance.
- `after(key, ms, callback)` and `every(key, ms, callback)` replace work under that key. Delays are positive milliseconds through `u32::MAX`. Use `None` for no job timeout. `cancel(key)` is idempotent and discards pending callbacks.
- Handle registration errors. A window accepts up to 1,024 registrations and 16 running jobs. Capacity, invalid delays and thread creation failures return `Busy`, `InvalidDelay` and `Unavailable` respectively.
- The job and its result must be `Send + 'static`. Move owned inputs into the job. Check `token.is_cancelled()` to stop early. A blocking job still occupies its slot until exit. Timeouts yield `Err(TaskError::Timeout)` and unwinding job panics yield `Err(TaskError::Panicked)`. Callbacks run on the component worker with mutable local state. They may capture thread-local values and should return quickly.
- Keyed moves, `v-show`, compatible reloads and rejected view replacements preserve the scope. Unmounting, replacing an instance or closing the window cancels it. A new row with the same key cannot receive the old result.

Desktop windows wake automatically. In offline tests, use `{"awaitTasks":true}` to deliver results with a five-second wait limit. This leaves virtual time unchanged. Use `{"advanceMs":100}` to advance only the clock. Advancing to the deadline first times out an undelivered job even if it has finished computing. See the [scenario](../examples/rust-jobs/test.json).

## Captured dragging

Use pointer events for scrubbing. Save the starting coordinate and value on press. Ignore hover moves when there is no active press.

```html
<button @pointerdown.capture="begin($event.clientX)"
        @pointerdown="$event.currentTarget.setPointerCapture($event.pointerId)"
        @pointermove="scrub($event.clientX)"
        @pointerup="commit()" @pointercancel="revert()">Scrub</button>
```

The capture modifier selects the dispatch phase. The inline method captures the pointer synchronously so moves outside the control still reach it. Release or cancellation ends capture. Use logical client coordinates to compute displacement. Capture alone does not suppress click. See [Timeline.rv](../examples/rust-workbench/kit/src/Timeline.rv).

### Transferring data

Use a Ruvis checkout with `drag-events=1` and `drag-effects=1` for this example. The source limits operations, the target accepts a drop during dragover, and the final dragend reports the confirmed result. A canceled start has no end event.

```html
<div :draggable="enabled"
     @dragstart.capture="$event.dataTransfer.effectAllowed = 'copyMove'"
     @dragstart="$event.dataTransfer.setData('text/plain', 'Parcel')"
     @dragend="finish($event.dataTransfer.dropEffect)">Source</div>
<div @dragover.prevent="$event.dataTransfer.dropEffect = 'move'"
     @drop.prevent="receive($event.dataTransfer)">Target</div>
```

The inline writes above run during dispatch. They support string literals in `setData`, `clearData`, `effectAllowed` and `dropEffect`. For computed values, synchronous Rust router listeners can use `ctx.data_transfer()`. A queued Rust handler receives an owned snapshot in `fn receive(&mut self, data: DataTransfer)`. Read `data.get_data("text/plain")` and `data.drop_effect`. In JS or TS use `data.getData("text/plain")` and `data.dropEffect`. Only dragstart and drop can read text. Native file paths stay out of these snapshots.

A literal or bound draggable value accepts true, false or the automatic default. In automatic mode links provide their authored URI and plain text, and images provide their authored URI. HTML serialization, image file export and automatic selection dragging remain open. See [Rust](../tools/events/Data.rv) and [TypeScript](../tools/events/DataTS.rv).

## Native graphics

Protocol 27 adds `<canvas :source="meter"/>` and `<drawing :source="world"/>`.
Use `CanvasSource` and `DrawingSource` fields from `ruvue_runtime::graphics`.
Size the nodes with CSS. Replace canvas frames or edit retained shapes by ID.
The initial API supports filled rectangles and closed polygons in logical units.
See [Timeline.rv](../examples/rust-workbench/kit/src/Timeline.rv).
External window and bitmap sources continue to use `surface`.

## Verify

- `python tools/check-rust-updates.py <CLI> --stress` compares the two paths with 1,000 rows. Run separately with `--lifetime` to sample memory over repeated cancellation and unmount cycles using Python's `psutil`. On Windows, run `powershell -NoProfile -File tools/check-rust-watch.ps1 <CLI> -Jobs` to verify desktop wakeups and timer continuity across reloads.

- `python tools/check-rust-updates.py <CLI> --compare` compares frames, elements and events at each step on the same native executable. It reports work counts, median and p95 times separately. Set `RUVUE_NATIVE_FULL=1` on a process to run the full reference path. Unset it to restore incremental evaluation.

- `python tools/check-rust-updates.py <CLI>` checks insertion, undo, redo, corrections and list costs. `cargo test -p ruvue-runtime --test native_transactions` checks event batches, delayed writes and rejected view changes.

- `ruvue test apps/cli/tests/fixtures/rust/nested/App.rv --scenario apps/cli/tests/fixtures/rust/nested/test.json --engine native --json` checks sibling key isolation, reordering, events, slots, editing and clearing.
- `ruvue test apps/cli/tests/fixtures/rust/bindings/App.rv --scenario apps/cli/tests/fixtures/rust/bindings/test.json --engine native --json` checks root attributes, dynamic classes and radio options. Confirm `requiresVm` is `false`.
- `python tools/check-rust-view.py <CLI> --cargo` records compilation units, links, hashes and file times. It compares rendered images before a color edit, after it and after restoring the source, and exercises a separate Cargo application via `prepare`.
- On Windows, `powershell -NoProfile -File tools/check-rust-watch.ps1 <CLI>` verifies the window, state, error recovery and CSS layout through UI Automation. Add `-Components` to verify that inserting and removing nested loops preserves keyed `.vue` child state. It also checks the restart notice after editing Rust code.
- `node tools/check-vue-templates.cjs <Vue installation directory>` compiles fixed templates with Vue 3.5.22 and checks nested sibling order and event arguments using equivalent data. Vue is used only in this compatibility check.

## Checking edits and locating errors

- `ruvue check App.rv --fast --json` validates structure, templates and contracts. It reports `checkMode: "contracts"` and `nativeChecked: false`. Project discovery may read Cargo metadata. Function bodies may still contain type errors.
- `ruvue check App.rv --json` uses full checking by default. For Rust applications it runs `cargo check` on the generated inspection host and reports `checkMode: "full"` and `nativeChecked: true` on success. Run build and test separately to verify linking and behavior. A script-only app without native modules reports nativeChecked as false. Run prepare first for an exported library to refresh its generated module.
- For mapped RV9002 diagnostics, file identifies the .rv or external .rs source. byte and endByte give a zero-based half-open UTF-8 byte range. line and column are one-based and count Unicode scalars. Use range for zero-based editor lines and UTF-16 offsets. rustcCode preserves the error identifier, related lists other mapped spans and rustc contains the original diagnostic including expansions. Dependencies or generated code may only have raw locations.

### Rust editor integration

`ruvue editor App.rv --json` returns a Rust 2024 module in text. Supply the entire unsaved component with `--stdin`. External src still reads the .rs file on disk. An incomplete Rust expression is accepted when the outer component can be parsed. Use file directly for external modules. For inline code, provide the virtual .rs file to rust-analyzer in a matching Cargo project. Add range.start.line to each module line and range.start.character only to columns on module line zero. Columns use UTF-16 units. For UTF-8 offsets, add byte. Verify sourceHash against SHA-256 of the entire target buffer before applying edits in reverse order.

Add `--format` for a rustfmt edit with range and newText. The command leaves the source untouched. Run `python tools/check-rust-editor.py <CLI>` with rust-analyzer, rust-src, rustfmt and Clippy installed. The test uses a temporary Cargo project and checks completion, definition, field rename, formatting and Cargo diagnostics. This interface does not provide an IDE extension or rename template bindings.

### Script dependencies in native mode

With `--engine native`, the CLI reports `RV9003` before building when a reachable component needs a VM. The JSON field `diagnostics[0].chain` lists the path from the entry to the script component. `file` and `byte` locate the start of the script body, and `range` is a zero-width UTF-16 range. Migrate reachable scripts to Rust or choose `--engine quickjs` or `--engine v8`. Check again after fixing the first chain.

Successful `context`, `check`, `emit`, `build` and `test` commands share three JSON fields after behavior selection.

- `behavior` is `static`, `rust`, `script` or `mixed`.
- `requiresVm` records whether the application entry needs a script engine. Static and pure Rust applications return `false`.
- `vmSources` lists the component sources with script adapters for mixed roots or the dependency path for legacy script roots. Entries without a VM return an empty array. Use runtime instrumentation to count engine creation and teardown.

### Prepared mixed applications

For a Cargo application containing Rust components and script components, select `quickjs` or `v8` in `[package.metadata.ruvue.runtime]` under `engine`. Set `default-features = false` on the `ruvue` dependency and enable the matching dependency feature. For example, use `features = ["v8"]` with `engine = "v8"`. No feature named `v8` on the consumer package is required.

Keep `ruvue::prepared!();` at crate root and call `run()` from `main`. Run `ruvue prepare` before `cargo build`. Engine selection is part of the generated Rust host and the view document. Changing the engine requires preparing and rebuilding the host. Editing a template or CSS within the existing contract updates the view alone. A hidden script component still contributes an engine dependency, but its VM is created only when needed.

Pure Rust continues to use `engine = "native"` with dependency defaults off. Existing script-only projects keep their current entry. This command does not rewrite your manifest or migrate an existing build script.

## Observing mounted element sizes

Use `<window @resize="refresh()">` for logical viewport changes. For a mounted
`<div id="panel"/>`, call these handlers after the first layout. The Rust
methods belong to the state implementation with a `width: f64` field.

```rust
fn start(&mut self, tasks: &mut Tasks<Self>) {
    let Some(panel) = tasks.host().document().get_element_by_id("panel") else { return };
    let Some(observer) = panel.observe(app::ObservationKind::Resize) else { return };
    tasks.on_web_ready("panel-size", &[ruvue_runtime::tasks::WebSource::Layout], move |state| {
        if let Some(rect) = observer.take_record().and_then(|entry| entry.content_rect) {
            state.width = rect.width;
        }
    }).unwrap();
}
fn stop(&mut self, tasks: &mut Tasks<Self>) {
    tasks.cancel("panel-size");
}
```

This JavaScript example uses runtime content-box options. For the narrower TypeScript surface see [layout observations](layout-events.md).

```js
import { document } from "ruvue/host"
const width = ref(0)
const observer = new document.defaultView.ResizeObserver(([entry]) => {
  if (entry.contentRect) width.value = entry.contentRect.width
})
function start() {
  const panel = document.getElementById("panel")
  if (panel) observer.observe(panel, { box: "content-box" })
}
function stop() { observer.disconnect() }
```

Content and device pixel sizes require Ruvis `layout-boxes 1` and
`intersection-geometry 1`. Hosts with only layout bounds omit these values.
A reference identifies one
mount. Reordering retains the subscription. A replacement needs a fresh
reference and observation.

Each observer reports changed targets in observation order after layout.
Content and border dimensions are logical, before transforms and clipping.
Choose `BorderBox` / `border-box` or `DevicePixelContentBox` /
`device-pixel-content-box` to track a different size. Only that size
triggers delivery. A hidden target with a previously nonzero size reports
zero. Cancellation invalidates pending delivery. Callbacks run on the
component worker and changes may coalesce. Delivery can follow presentation.
Browser pre-paint depth iteration and resize loop errors are not implemented.
See [Rust](../tools/events/Observe.rv) and [TypeScript](../tools/events/ObserveTS.rv).
