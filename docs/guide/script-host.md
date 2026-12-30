# Script host API

[中文](script-host.zh-CN.md) · [Types](../../types/ruvue.d.ts) · [Machine-readable reference](../reference/capabilities.json)

Use a Rust action with `&mut Tasks<Self>`. Its generated module imports `app`. Other Rust modules can import `ruvue::app`. Rust actions use the same per-window command port as the two script engines and run without a VM. Include the declaration file in your TypeScript project for built-in module types. Use the CLI and runtime from the same checkout.

## Change a selection

[App.rv](../../examples/host-api/App.rv) and [Script.rv](../../examples/host-api/Script.rv) replace one emoji in `A🙂B` and undo that edit. Give the native input a unique `id="note"`. Component `ref` and `useTemplateRef` keep their existing contracts.

```vue
<template>
  <window title="Script host" width="400px" height="260px">
    <input id="note" aria-label="Note" v-model="note"/>
    <button @click="edit()">Replace emoji</button>
    <button @click="undo()">Undo</button>
    <button @click="schedule()">Schedule</button>
    <text>Value {{ note }}</text>
    <text>{{ status }}</text>
  </window>
</template>

<script lang="rust">
struct State { note: String, status: String }
fn init() -> State { State { note: "A🙂B".into(), status: "Ready".into() } }
impl State {
    fn edit(&mut self, tasks: &mut Tasks<Self>) {
        let host = tasks.host();
        host.window(app::Window::Title(format!("Notes on {}", app::PLATFORM)));
        if let Some(note)=host.document().get_element_by_id("note") {
            note.focus();
            note.set_selection_range(1,3,app::SelectionDirection::Backward);
            note.insert_text("x".into());
        }
    }
    fn undo(&mut self, tasks: &mut Tasks<Self>) {
        if let Some(note)=tasks.host().document().get_element_by_id("note") {
            note.focus();
            note.undo();
        }
    }
    fn schedule(&mut self, tasks: &mut Tasks<Self>) {
        if tasks.host().document().get_element_by_id("note").is_some_and(|e| e.get_bounding_client_rect().is_some()) {
            self.status = "Waiting".into();
            let _ = tasks.debounce("save", 100, |s| s.status = "Saved".into());
        }
    }
}
</script>
```

```vue
<template>
  <window title="Script host" width="400px" height="260px">
    <input id="note" aria-label="Note" v-model="note"/>
    <button @click="edit">Replace emoji</button>
    <button @click="undo">Undo</button>
    <button @click="schedule">Schedule</button>
    <text>Value {{ note }}</text>
    <text>{{ status }}</text>
  </window>
</template>

<script setup lang="ts">
import { currentWindow, document, platform } from "ruvue/host"
import { debounce } from "ruvue/timers"
const note = ref("A🙂B")
const status = ref("Ready")
function edit() {
  currentWindow({ title: "Notes on " + platform })
  document.getElementById("note").focus()
  document.getElementById("note").setSelectionRange(1,3)
  document.getElementById("note").insertText("x")
}
function undo() {
  document.getElementById("note").focus()
  document.getElementById("note").undo()
}
function schedule() {
  if (document.getElementById("note").getBoundingClientRect()) {
    status.value = "Waiting"
    debounce("save", () => { status.value = "Saved" }, 100)
  }
}
</script>
```

## Environment and timers

- Rust exposes `app::{PLATFORM, ARCH, FAMILY, DEBUG}`. Import `platform, arch, family, debug` from `ruvue/host` in JS/TS. Debug reports Rust debug assertions.
- Rust uses after and every. JS and TS use setTimeout and setInterval. Delays range from 1 to 2147483647 ms.
- In Rust, `tasks.set_timeout_action(key, ms, action)` schedules a one-shot component action with HTML timer nesting. Zero uses the host minimum of 1 ms. The seventh and subsequent timers in a nested chain wait at least 4 ms. Cancel with `tasks.cancel(key)`.
- `debounce` replaces the pending callback. `throttle` schedules the first callback at the trailing edge and returns false for subsequent requests before that deadline. Rust takes `(key, ms, callback)`, JS/TS takes `(key, callback, ms)` from `ruvue/timers`. Use positive integer milliseconds up to 2147483647 across languages. Use distinct keys per operation. Timers belong to their component and are cancelled on unmount.

## Desktop commands

`host.window(app::Window::Title("Notes".into()))` and `currentWindow({title:"Notes"})` return whether the event loop accepted the request. Only the window manager knows the resulting state. Call after first presentation. Preview/test hosts decline desktop requests. See the declaration file for the wire format.

| Request | Meaning |
|---|---|
| title, visible, focus, close, redraw | Current window only |
| minimize, maximize, restore | Restore sends false to both operations |
| fullscreen, decorations, resizable, drag | Borderless fullscreen. Drag requires an active pointer press |
| resize, limits, monitor | Positive logical client size, optional min/max pair, monitor index and logical offset |
| updateInterval | Background pacing in milliseconds. Zero disables pacing |

Use host.read_text() or host.write_text(text) and consume host.take_text_result(id) once. Release unused requests with host.cancel_text_request(id). JS and TS expose navigator.clipboard.readText() and navigator.clipboard.writeText(text) as promises. Desktop only, one outstanding request per window, 1 MiB write limit.

## Elements and events

Use `tasks.host().document()` or import `document` from `ruvue/host`. Queries and edits run on the UI thread. Geometry uses the latest layout in logical pixels without forcing reflow. Script `WebElement.addEventListener` callbacks run during dispatch. A non-passive listener can prevent a cancelable default action. Rust `Subscription::drain` reads notifications after dispatch. See [ScopedScript.rv](../../examples/host-api/ScopedScript.rv) for capture and removal.

## Input, graphics and motion

Both scripts use the first template and CSS. Paint submits one complete frame. Consume the receipt once in a later action with Rust `host.take_result(ticket)` or the script module’s `takeResult(ticket)`.

```vue
<template>
  <window>
    <button @click="paint()">Paint</button>
    <canvas id="grid" class="box"/>
  </window>
</template>
<style>.box { width: 120px; height: 80px; }</style>
<script lang="rust">
struct State { ticket: u64 }
fn init() -> State { State { ticket: 0 } }
impl State {
    fn paint(&mut self, tasks: &mut Tasks<Self>) {
        if let Some(grid) = tasks.host().document().get_element_by_id("grid") {
            self.ticket = grid.paint(vec![
                app::Paint::FillColor([15, 90, 212, 255]),
                app::Paint::FillRect([0., 0., 100., 60.])
            ]).unwrap_or_default();
        }
    }
}
</script>
```

```vue
<script setup lang="ts">
import { document } from "ruvue/host"
const ticket = ref("")
function paint() {
  ticket.value = document.getElementById("grid")?.native.canvas([
    {fillColor:[15,90,212,255]}, {fillRect:[0,0,100,60]}
  ]) || ""
}
</script>
```

See [Rust](../../examples/host-api/Studio.rv), [TypeScript](../../examples/host-api/StudioScript.rv) and [input events](../../examples/host-api/Input.rv). The TS example also works as JavaScript.

- **Input**. `element.listen(app::Listener::Events)` and `el.native.listen("events")` drain the latest 128 events in order per mount. Register scoped shortcuts, raw contacts, touch or mouse gestures and text drag and drop. Physical shortcuts require physical codes. Contact and drop positions are physical. A script gesture cannot replace template drag handlers.
- **Removal**. With CLI renderer capability `listener-lifecycle` 1, pass the registration ticket as a string to `Listener::Unlisten` or `el.native.listen({unlisten:ticket})` on the same element. Stale and repeated removals return `unchanged`. Registry Ruvis 0.2.6 supports removal. Removing the node clears registrations.
- **Graphics**. `paint` replaces the complete Canvas frame. `draw` updates Drawing objects by ID. Use empty leaves with `id` for script batches. Rust `:source` retains ownership of its own graphics. Each batch accepts up to 4096 commands. Canvas uses logical pixels. Drawing `hit` takes world coordinates. Convert viewport points with `unproject`. Place `export` last for PNG output up to 512×512. A backend failure may leave earlier edits applied. Path or bitmap submission does not confirm GPU presentation.
- **Motion**. `el.motion(Motion::Play(animation))` or `el.native.motion({play:animation})` uses milliseconds, logical pixels and radians. Include offsets 0 and 1 on each track. `update` retains the timeline. `play` replaces the script animation. Pause, resume, freeze or cancel to restore. `sample` reads the clock and `presented` reads the last applied values. Reduced motion removes delay and duration and runs once at submission. `next_frame()` or `el.native.nextFrame()` resolves at the next host snapshot without promising a display refresh.

## Open windows and handle close requests

Run the [Rust](../../examples/host-api/Windows.rv) or [TypeScript](../../examples/host-api/WindowsScript.rv) example. Click Child, then Receive in the original window. After Ready w1, click Send and then Receive in the child. Each instance owns its component state.

```vue
<template><window><button @click="open()">Details</button></window></template>
<script lang="rust">
struct State { count: i32 }
fn init() -> State { State { count: 0 } }
impl State {
fn open(&mut self, tasks: &mut Tasks<Self>) {
    let _id = tasks.host().open_window(app::OpenWindow {
        title: "Details".into(), size: [420, 440], owned: true,
        modal: false, data: "item-42".into()
    });
}
}
</script>
```

```vue
<template><window><button @click="open">Details</button></window></template>
<script setup lang="ts">
import { openWindow } from "ruvue/host"
function open() {
  const id = openWindow({ title: "Details", size: [420,440], owned: true, data: "item-42" })
}
</script>
```

Ordinary desktop builds connect the command port at first presentation. Each open starts another instance of the same entry. Read launch data from `window_info()` / `windowInfo()` in an action. Sizes are logical pixels, 1–16384 per axis. Owned windows close with their owner. Modal windows require ownership and block owner input. Independent windows can outlive their opener. The limit is 64 concurrent windows including reservations. Offline tests, single-document watch and dedicated probes lack this port.

An ID confirms submission only. Drain events with `take_window_events()` / `takeWindowEvents()`. First presentation sends `ChildReady` / `childReady` to the opener. Direct children and openers exchange text via `post_window` / `postWindow`. True means queued. Launch data and each message are limited to 65536 UTF-8 bytes. Each queue holds 128 events and rejects messages at 127. Consecutive Changed events coalesce. Older notifications can expire at capacity. Drain promptly. IDs expire on close.

Registry Ruvis 0.2.6 supports multiple windows and desktop events. Local overrides need `desktop-events = 1` for the following operations. Check `windowInfo()?.desktopEvents`. Without support, state is absent and queries and guards return false. `query_window()` / `queryWindow()` requests an asynchronous Snapshot. `window_state()` / `windowState()` reads the last observation. Position and client size use physical pixels. Minimized sizes may be zero. Monitor indices are local to a snapshot. Unknown platform values are absent.

Enable `guard_close(true)` / `guardClose(true)` to defer OS close requests and `request_close()` / `requestClose()`. Read pending_close / pendingClose from WindowInfo and pass it to `resolve_close(id, allow)` / `resolveClose(id, allow)`. In the example click Guard, Request and either Keep or Approve. Keep a way to resolve pending requests even when a hidden window cannot redraw. Direct Close and cascading owner shutdown bypass guards.

## Virtual rows, grids and frame reports

Run the [Rust](../../examples/host-api/Collections.rv) or [TypeScript](../../examples/host-api/CollectionsScript.rv) example. Click Load, Locate, Inspect and Report, then Reset and Verify. Reserve an empty `<div id="rows" class="view"/>` with explicit CSS width and height. Leave children, scrolling and interaction roles to the provider. Split the fragments below across successive handlers. Store the ticket in `stats: u64` in Rust or a ref in TS.

```rust
// Inside a Rust action with tasks: &mut Tasks<Self>
let host = tasks.host();
if let Some(list) = host.document().get_element_by_id("rows") {
    list.profile(true);
    list.collection(app::Collection::Rows(vec![
        (42, 24., "First".into()), (9, 32., "Second".into())
    ]));
}
// In a later action after layout
if let Some(list) = host.document().get_element_by_id("rows") {
    list.collection(app::Collection::Seek(9));
    self.stats = list.report().unwrap_or_default();
}
// After the host processes the request
if let Some(app::Reply::Data(report)) = host.take_result(self.stats) {
    let json = report.to_string();
}
```

```ts
import { document, takeResult } from "ruvue/host"
const list = document.getElementById("rows")
list.native.profile(true)
list.native.collection({rows:[[42,24,"First"],[9,32,"Second"]]})
// After layout
list.native.collection({seek:9})
const ticket = list.native.report()
// After the host processes the request
const reply = ticket && takeResult(ticket)
if (reply && reply.status === "data") {
  const json = JSON.stringify(reply.value)
}
```

- Use `WebElement::collection` in Rust and `native.collection(…)` in TS / JS. Look up nodes with `document.getElementById`. Invalid requests may return no ticket or later resolve to Rejected. References expire on unmount. Wait for layout after installation and again after moving before checking mount status.
- `Rows` replaces up to 100,000 rows with unique u32 keys, logical heights and labels. `Row(key)` reads the current index, offset and mount status, including offscreen keys. `Seek(key)` and `SeekIndex(index)` align the top subject to range clamping. Mounted includes overscan and does not prove visibility. Use template loops for custom component rows.
- Create `Grid {name,size,tracks}` once. Use zero-based [row,column] addresses, counts up to one million per axis and logical height/width tracks. `Cells` writes sparse text. Empty strings delete. Each batch accepts up to 4096 distinct addresses and each grid stores up to 65536 populated cells. Each list or grid allows 4 MiB of text and 4096 UTF-8 bytes per label. `Freeze` pins leading rows and columns. `Resize(axis,index,size)` uses axis 0 for rows and 1 for columns. `Select` takes a half-open rectangle or null. `Reveal` scrolls minimally. `Cell` reads offscreen labels, mount state, frozen prefixes, track sizes and selection. `Hit` maps window physical pixels to an address. TS uses camelCase variant names.
- `MeasureRows(vec![(key, height)])` takes measured logical heights for up to 4,096 distinct keys. Updates keep the top key and its local offset subject to end clamping. A missing key rejects the batch. Identical heights return Unchanged. Read the updated `height` via `Row`. Labels stay in the host. The renderer still rebuilds its height index once per changed batch.
- `MergedGrid {name,size,tracks,merges}` (`mergedGrid` in TS) accepts up to 1,024 disjoint half-open rectangles at creation. Members share the top-left label. Writing two members of one region in one `Cells` batch rejects the entire batch. `Cell` returns the requested address and its track sizes with the merged label and mount status.
- `profile(true)` enables timing for this window. `report()` returns the latest completed host frame. Requests and failures count immediately processed commands since activation, excluding pre-queue refusals and deferred tickets. Frame numbers identify host snapshots. In `ns` text painting is part of painting. Desktop present includes window processing and is null offline. Resources include text cache entries, software render cache bytes and pending image status only. Reports omit text content, paths and raw input. Serialize the reply to JSON and choose storage in the application. `profile(false)` clears the report. Later report requests return Rejected.
