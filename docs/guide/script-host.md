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
