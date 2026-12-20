# Script host API

[中文](script-host.zh-CN.md) · [Types](../../types/ruvue.d.ts) · [Machine-readable reference](../reference/capabilities.json)

Use a Rust action with `&mut Tasks<Self>`. Its generated module imports `app`. Other Rust modules can import `ruvue::app`. Rust actions use the same per-window command port as the two script engines and run without a VM. Include the declaration file in your TypeScript project for built-in module types. Use the CLI and runtime from the same checkout.

## Change a selection

[App.rv](../../examples/host-api/App.rv) and [Script.rv](../../examples/host-api/Script.rv) replace one emoji in `A🙂B` and undo that edit. Give the native input a unique `id="note"`. Component `ref` and `useTemplateRef` keep their existing contracts.

```vue
<script lang="rust">
struct State { note: String, status: String }
fn init() -> State { State { note: "A🙂B".into(), status: "Ready".into() } }
impl State {
    fn edit(&mut self, tasks: &mut Tasks<Self>) {
        let host = tasks.host();
        host.window(app::Window::Title(format!("Notes on {}", app::PLATFORM)));
        host.act("note", app::Action::Focus);
        host.act("note", app::Action::Select([1, 3]));
        host.act("note", app::Action::Insert("x".into()));
    }
    fn undo(&mut self, tasks: &mut Tasks<Self>) {
        tasks.host().act("note", app::Action::Focus);
        tasks.host().act("note", app::Action::Undo);
    }
    fn schedule(&mut self, tasks: &mut Tasks<Self>) {
        if tasks.host().element("note").is_some_and(|e| e.bounds.is_some()) {
            self.status = "Waiting".into();
            let _ = tasks.debounce("save", 100, |s| s.status = "Saved".into());
        }
    }
}
</script>
```

```vue
<script setup lang="ts">
import { currentWindow, element, platform } from "ruvue/host"
import { debounce } from "ruvue/timers"
const note = ref("A🙂B")
const status = ref("Ready")
function edit() {
  currentWindow({ title: "Notes on " + platform })
  element("note").act("focus")
  element("note").act({ select: [1, 3] })
  element("note").act({ insert: "x" })
}
function undo() {
  element("note").act("focus")
  element("note").act("undo")
}
function schedule() {
  if (element("note").snapshot()?.bounds) {
    status.value = "Waiting"
    debounce("save", () => { status.value = "Saved" }, 100)
  }
}
</script>
```

## S0 · Environment and timers

- Rust exposes `app::{PLATFORM, ARCH, FAMILY, DEBUG}`. Import `platform, arch, family, debug` from `ruvue/host` in JS/TS. Debug reports Rust debug assertions.
- Rust `once` and `delay` alias `after(key, ms, callback)`. Use `every` for repetition. JS/TS `once(fn, ms)` and `delay(fn, ms)` alias `setTimeout`. `cancel` takes a Rust key or JS key/timer ID.
- `debounce` replaces the pending callback. `throttle` schedules the first callback at the trailing edge and returns false for subsequent requests before that deadline. Rust takes `(key, ms, callback)`, JS/TS takes `(key, callback, ms)` from `ruvue/timers`. Use positive integer milliseconds up to 2147483647 across languages. Use distinct keys per operation. Timers belong to their component and are cancelled on unmount.

## S1 · Desktop commands

`host.window(app::Window::Title("Notes".into()))` and `currentWindow({title:"Notes"})` return whether the event loop accepted the request. Only the window manager knows the resulting state. Call after first presentation. Preview/test hosts decline desktop requests. See the declaration file for the wire format.

| Request | Meaning |
|---|---|
| title, visible, focus, close, redraw | Current window only |
| minimize, maximize, restore | Restore sends false to both operations |
| fullscreen, decorations, resizable, drag | Borderless fullscreen. Drag requires an active pointer press |
| resize, limits, monitor | Positive logical client size, optional min/max pair, monitor index and logical offset |
| updateInterval | Background pacing in milliseconds. Zero disables pacing |

Text clipboard access is explicit. Request `host.clipboard(app::Clipboard::Read)` or `clipboard("read")`. Write via `Clipboard::Write(text)` or `clipboard({write:text})`. Poll `take_clipboard()` or `takeClipboard()` on a later turn. One pending request or unconsumed reply per window, maximum 1 MiB. No automatic reads. A missing reply is pending or absent. Success carries text for reads and null for writes. Errors carry a message. Desktop access depends on OS permissions.

## S2 · Presented data and actions

Use `host.viewport()` / `viewport()` and `host.element(id)` / `element(id).snapshot()`. Reads return the last frame, may be absent before mounting and do not subscribe reactive state. Viewport reports logical and physical size, appearance, reduced motion and mounted count. Use `logical_point` to convert physical coordinates. Element bounds are logical x, y, width, height. Vertical scroll is position and maximum. Hidden tracks the mounted hierarchy and does not imply geometric occlusion.

`act` accepts at most 256 queued actions. IDs must be unique. The UI thread rechecks instance identity and ancestor state when draining. An unmounted or replaced target cannot receive the stale request. Success is queue admission. Read the next snapshot for effects. Editing actions require focus, use the native undo stack and route changes through the model. Explicit selection uses directed UTF-16 offsets. Split surrogate pairs and invalid grapheme boundaries are rejected. Active IME composition blocks edits. Password text and selection are omitted. Insertions are limited to 64 KiB.

[Drawing.rv](../../examples/host-api/Drawing.rv) submits a logical window point to a mounted Rust Drawing viewport. Read `pick` next turn. A hit carries a decimal string ID and world coordinates. An in-viewport miss has no shape. Rust `DrawingSource` exposes `shapes`, `len`, `is_empty` and `camera_state`. Standalone JS cannot construct a Rust Drawing source.

## Verification and limits

Run `python tools/host-api.py target/debug/ruvue.exe` after building the CLI. This covers five language/engine combinations and native picking. Real focus, decorations, drag, monitor selection and clipboard permissions depend on the system. S3 still needs authoritative window-manager acknowledgements, live monitor/state queries and editor composition control. No guessed values are returned. Keep UI changes in templates and CSS. A changed host contract requires rebuilding the host.

## Contract 2 · Native references and results

See [Scoped.rv](../../examples/host-api/Scoped.rv), [ScopedScript.rv](../../examples/host-api/ScopedScript.rv) and [Inspect.rv](../../examples/host-api/Inspect.rv). Static `native-ref="note"` may repeat. IDs stay unique. Rust `host.reference` looks up a unique ID. `host.elements(name, None)` and TS `elements(name)` return matches in live order. Choose an explicit root. `children` includes all matching descendants across nested components. References pin one mount. Query again for the new order after a move. Component refs are unchanged. The optional RVUI v2 bit 62 requires a matching host when used.

```vue
<script lang="rust">
fn select(state: &mut State, tasks: &mut Tasks<State>) {
    if let Some(root) = tasks.host().reference("second") {
        if let [editor] = &root.children("note")[..] {
            editor.focus();
            editor.request(app::Action::Select([1, 3]));
            state.ticket = editor.request(app::Action::Selected).unwrap_or_default();
        }
    }
}
</script>
```

```vue
<script setup lang="ts">
import { elements, takeResult } from "ruvue/host"
const ticket = ref("")
function select() {
  const editor = elements("second")[0]?.children("note")[0]
  if (!editor) return
  editor.request("focus")
  editor.request({select:[1,3]})
  ticket.value = editor.request("selected") || ""
}
function read() {
  const reply = takeResult(ticket.value)
  if (reply?.status === "text") return reply.value
}
</script>
```

- `request` returns None or null on refusal. Consume a ticket once in a later event via `host.take_result` or `takeResult`. The window keeps 256 replies. Pending, consumed and evicted tickets return no result. Applied means processed on the UI thread. Other outcomes include unchanged, cancelled on stale mount, rejected on invalid state and unsupported for unavailable clipboard. OS confirmation and presentation remain separate.
- `tasks.watch_host` and `watchHost` sample on component timers in milliseconds. The callback runs on first sample and changes, coalescing intermediate values. Use comparable snapshots or JSON data. Cancel by key in Rust or via the returned function in TS. Unmount disposes the timer. Polling wakes the host. Use `revision()` for manual comparisons.
- `horizontal` and `scroll` give current and maximum offsets. `smooth` takes a logical destination and milliseconds. `reveal` scrolls ancestors. `firstFocus` targets the first eligible descendant. `local` maps a physical window pixel to a clipped local physical point. `measure` takes positive logical width or null and returns width, height and first baseline for text. `caret` gives physical x, y and height.
- `selectText` selects ordinary text. `selectionText` reads scene selection and `selected` reads editor selection. `placeCaret` takes physical coordinates and an extend flag. `type` groups typing for undo, `insert` commits independently. Cut deletes only on successful copy. The second `announce` argument enables assertive announcements. See [types](../../types/ruvue.d.ts).

## Host contract 3 · Input, graphics and motion

Both scripts use the first template and CSS. Paint submits one complete frame. Consume the receipt once in a later action with Rust `host.take_result(ticket)` or the script module’s `takeResult(ticket)`.

```vue
<template>
  <window>
    <button @click="paint">Paint</button>
    <canvas native-ref="grid" class="box"/>
  </window>
</template>
<style>.box { width: 120px; height: 80px; }</style>
<script lang="rust">
struct State { ticket: u64 }
fn init() -> State { State { ticket: 0 } }
impl State {
    fn paint(&mut self, tasks: &mut Tasks<Self>) {
        if let Some(grid) = tasks.host().elements("grid", None).first() {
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
import { elements } from "ruvue/host"
const ticket = ref("")
function paint() {
  ticket.value = elements("grid")[0]?.request({canvas:[
    {fillColor:[15,90,212,255]}, {fillRect:[0,0,100,60]}
  ]}) || ""
}
</script>
```

See [Rust](../../examples/host-api/Studio.rv), [TypeScript](../../examples/host-api/StudioScript.rv) and [input events](../../examples/host-api/Input.rv). The TS example also works as JavaScript.

- **Input**. `element.listen(app::Listener::Events)` and `el.request({listen:"events"})` drain the latest 128 events in order per mount. Register scoped shortcuts, raw contacts, touch or mouse gestures and text drag and drop. Physical shortcuts require physical codes. Contact and drop positions are physical. A script gesture cannot replace template drag handlers.
- **Removal**. With CLI renderer capability `listener-lifecycle` 1, pass the registration ticket as a string to `Listener::Unlisten` or `{listen:{unlisten:ticket}}` on the same element. Stale and repeated removals return `unchanged`. Registry Ruvis 0.2.3 supports removal. An explicit legacy 0.2.2 renderer returns `unsupported`. It can clear all shortcuts on the node, disable a drag source or reject text drops. Rejection keeps the underlying slot. Removing the node clears registrations.
- **Graphics**. `paint` replaces the complete Canvas frame. `draw` updates Drawing objects by ID. Use empty leaves with `native-ref` for script batches. Rust `:source` retains ownership of its own graphics. Each batch accepts up to 4096 commands. Canvas uses logical pixels. Drawing `hit` takes world coordinates. Convert viewport points with `unproject`. Place `export` last for PNG output up to 512×512. A backend failure may leave earlier edits applied. Path or bitmap submission does not confirm GPU presentation.
- **Motion**. `animate` or `{motion:{play:animation}}` uses milliseconds, logical pixels and radians. Include offsets 0 and 1 on each track. `update` retains the timeline. `play` replaces the script animation. Pause, resume, freeze or cancel to restore. `sample` reads the clock and `presented` reads the last applied values. Reduced motion removes delay and duration and runs once at submission. `next_frame()` or `request("nextFrame")` resolves at the next host snapshot without promising a display refresh.

## Open windows and handle close requests

Run the [Rust](../../examples/host-api/Windows.rv) or [TypeScript](../../examples/host-api/WindowsScript.rv) example. Click Child, then Receive in the original window. After Ready w1, click Send and then Receive in the child. Each instance owns its component state.

```vue
<template><window><button @click="open">Details</button></window></template>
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

Registry Ruvis 0.2.3 supports multiple windows and desktop events. Local overrides need `desktop-events = 1` for the following operations. Check `windowInfo()?.desktopEvents`. Without support, state is absent and queries and guards return false. `query_window()` / `queryWindow()` requests an asynchronous Snapshot. `window_state()` / `windowState()` reads the last observation. Position and client size use physical pixels. Minimized sizes may be zero. Monitor indices are local to a snapshot. Unknown platform values are absent.

Enable `guard_close(true)` / `guardClose(true)` to defer OS close requests and `request_close()` / `requestClose()`. Read pending_close / pendingClose from WindowInfo and pass it to `resolve_close(id, allow)` / `resolveClose(id, allow)`. In the example click Guard, Request and either Keep or Approve. Keep a way to resolve pending requests even when a hidden window cannot redraw. Direct Close and cascading owner shutdown bypass guards.

## Virtual rows, grids and frame reports

Run the [Rust](../../examples/host-api/Collections.rv) or [TypeScript](../../examples/host-api/CollectionsScript.rv) example. Click Load, Locate, Inspect and Report, then Reset and Verify. Reserve an empty `<div id="rows" class="view"/>` with explicit CSS width and height. Leave children, scrolling and interaction roles to the provider. Split the fragments below across successive handlers. Store the ticket in `stats: u64` in Rust or a ref in TS.

```rust
// Inside a Rust action with tasks: &mut Tasks<Self>
let host = tasks.host();
if let Some(list) = host.reference("rows") {
    list.profile(true);
    list.collection(app::Collection::Rows(vec![
        (42, 24., "First".into()), (9, 32., "Second".into())
    ]));
}
// In a later action after layout
if let Some(list) = host.reference("rows") {
    list.collection(app::Collection::Seek(9));
    self.stats = list.report().unwrap_or_default();
}
// After the host processes the request
if let Some(app::Reply::Data(report)) = host.take_result(self.stats) {
    let json = report.to_string();
}
```

```ts
import { elements, takeResult } from "ruvue/host"
const list = elements("rows")[0]
list.request({profile:true})
list.request({collection:{rows:[[42,24,"First"],[9,32,"Second"]]}})
// After layout
list.request({collection:{seek:9}})
const ticket = list.request("report")
// After the host processes the request
const reply = ticket && takeResult(ticket)
if (reply && reply.status === "data") {
  const json = JSON.stringify(reply.value)
}
```

- Use `ElementRef::collection` in Rust and `request({collection:…})` in TS / JS. Use `elements` for native refs. Invalid requests may return no ticket or later resolve to Rejected. References expire on unmount. Wait for layout after installation and again after moving before checking mount status.
- `Rows` replaces up to 100,000 rows with unique u32 keys, logical heights and labels. `Row(key)` reads the current index, offset and mount status, including offscreen keys. `Seek(key)` and `SeekIndex(index)` align the top subject to range clamping. Mounted includes overscan and does not prove visibility. Use template loops for custom component rows.
- Create `Grid {name,size,tracks}` once. Use zero-based [row,column] addresses, counts up to one million per axis and logical height/width tracks. `Cells` writes sparse text. Empty strings delete. Each batch accepts up to 4096 distinct addresses and each grid stores up to 65536 populated cells. Each list or grid allows 4 MiB of text and 4096 UTF-8 bytes per label. `Freeze` pins leading rows and columns. `Resize(axis,index,size)` uses axis 0 for rows and 1 for columns. `Select` takes a half-open rectangle or null. `Reveal` scrolls minimally. `Cell` reads offscreen labels, mount state, frozen prefixes, track sizes and selection. `Hit` maps window physical pixels to an address. TS uses camelCase variant names.
- `MeasureRows(vec![(key, height)])` takes measured logical heights for up to 4,096 distinct keys. Updates keep the top key and its local offset subject to end clamping. A missing key rejects the batch. Identical heights return Unchanged. Read the updated `height` via `Row`. Labels stay in the host. The renderer still rebuilds its height index once per changed batch.
- `MergedGrid {name,size,tracks,merges}` (`mergedGrid` in TS) accepts up to 1,024 disjoint half-open rectangles at creation. Members share the top-left label. Writing two members of one region in one `Cells` batch rejects the entire batch. `Cell` returns the requested address and its track sizes with the merged label and mount status.
- `profile(true)` enables timing for this window. `report()` returns the latest completed host frame. Requests and failures count immediately processed commands since activation, excluding pre-queue refusals and deferred tickets. Frame numbers identify host snapshots. In `ns` text painting is part of painting. Desktop present includes window processing and is null offline. Resources include text cache entries, software render cache bytes and pending image status only. Reports omit text content, paths and raw input. Serialize the reply to JSON and choose storage in the application. `profile(false)` clears the report. Later report requests return Rejected.
