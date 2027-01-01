# Native host API

[简体中文](native-host.zh-CN.md) · [Docs](../README.md) · [Web API](../web-api.md)

Accept `&mut Tasks<Self>` in an action to access the current window. Query mounted elements through `tasks.host().document()`. Handle `None` when an element has unmounted or layout data is unavailable. Window commands are queued. A read immediately after a command may still see the previous layout.

## Selection, undo and delayed saves

In `A🙂B` the emoji occupies two UTF-16 code units. Replace the range `1..3`, then choose Undo to restore it. Schedule waits for available bounds before scheduling a save. Scheduling another save with the same key restarts the delay.

[App.rv](../../examples/host-api/App.rv)

```vue
<template title="Native host" width="400px" height="260px">
    <input id="note" aria-label="Note" v-model="note"/>
    <button @click="edit()">Replace emoji</button>
    <button @click="undo()">Undo</button>
    <button @click="schedule()">Schedule</button>
    <text>Value {{ note }}</text>
    <text>{{ status }}</text>
  </template>

<script lang="rust">
struct State { note: String, status: String }
fn init() -> State { State { note: "A🙂B".into(), status: "Ready".into() } }
impl State {
    fn edit(&mut self, tasks: &mut Tasks<Self>) {
        let host = tasks.host();
        let _ = host.browser_window().and_then(|w| w.set_title(format!("Notes on {}", app::PLATFORM)));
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

```sh
ruvue test examples/host-api/App.rv --scenario examples/host-api/smoke.json
ruvue capabilities --json
```

## Desktop extensions

- [Child windows, messages and close requests](../../examples/host-api/Windows.rv)

- [Input, drawing, motion and frame reports](../../examples/host-api/Studio.rv)

- [Virtual rows](../../examples/host-api/Rows.rv)

- [Collection navigation](../../examples/host-api/Collections.rv)

- [Scoped element queries](../../examples/host-api/Scoped.rv)

## Electron Lite windows

Obtain a weak window handle with `tasks.host().browser_window()?` and its app with `win.app()?`. The desktop loop owns App. Readiness follows the first presentation. A when_ready callback must not block and runs inline if already ready. IDs include a run identity. Use their display form only for logs. See the [window example](../../examples/host-api/Windows.rv).

`BrowserWindow::new(&win, options)` reserves a same-entry window. Width and height are client DIP from 1 to 16384, default 800 by 600. Modal windows require the opener as parent. The title excludes NUL and is limited to 16384 UTF-8 bytes. Data is limited to 65536 bytes. A run holds up to 64 reservations. Wait for ChildReady or OpenFailed. Commands return dispatch acceptance or WindowError. get_content_size divides the last physical client size by scale. Optional physical outer positions are not global DIP.

`show()` requests visibility then focus. `hide()` requests hiding and `focus()` only requests focus. `maximize()` requests visibility then maximization without explicitly requesting focus. A rejected second command leaves the first queued. `restore()` clears minimization only. Use `unmaximize()` to leave maximized mode and `set_resizable(bool)` to control interactive resizing. The OS may decline focus.

`is_visible()`, `is_focused()`, `is_minimized()`, `is_maximized()` and `is_full_screen()` read the last observation. Missing flags return Unavailable. Request a refresh with `query_snapshot()` and wait for Snapshot. WindowEvent transitions require two known observations. Resize tracks physical client size, frame size or scale and Move tracks physical frame position. Title readback is unavailable. `get_parent_window()` and `get_child_windows()` use direct registry ownership including reservations, excluding independent openers.

On Windows, import Menu, MenuItem and Tray from `ruvue::electron`. See `examples/host-api/Windows.rv`. Calling `Menu::build_from_template(items)?.popup(&win)?` queues a flat menu with 1–128 items. Use unique IDs from 1 to 2147483647 and nonblank labels without controls up to 256 UTF-8 bytes. Disabled empty ID-zero separators may only appear between actions. Check MenuClosed for selection (None on cancellation) or MenuFailed for failure.

Keep one `Tray::new(&win, rgba)?` handle per window with 32×32 RGBA8 bytes. Observe TrayReady or TrayFailed, set_tool_tip (up to 127 UTF-16 units without NUL), set_context_menu (None clears), and handle TrayClick, MenuClosed and TrayRemoved. Destroying or dropping the handle or closing its window removes the icon. No background residency.

Read the latest theme with `win.native_theme().should_use_dark_colors()?`. Unknown observations return Unavailable. NativeThemeUpdated reports changes between known values.

Use `win.screen()` for the latest observed `get_primary_display()`, `get_all_displays()`, `get_display_nearest_point(Point { x, y })` and `get_display_matching(rect)`. Import Point and Rectangle from `ruvue::electron`. Display exposes `id()`, `bounds()`, `scale_factor()` and `work_area()`. Work area, global cursor and frame setters return Unsupported without driver support and Unavailable for a missing observation. IDs are scoped to a continuous connection within the current event loop. Windows samples the cursor at observation time. For a fresh `get_cursor_screen_point()`, request a snapshot and wait for its reply.

`get_bounds()`, `get_position()` and `get_size()` read the outer frame in integer DIP. `get_content_bounds()` reads the client rectangle. `get_content_size()` retains fractional precision. Windows supports `set_bounds(Rectangle { x, y, width, height })`, `set_position(x, y)` and `set_size(width, height)`. Origins are signed and each extent must be 1–16384 DIP. Other platforms return Unsupported for frame writes.

close supports a deferred guard and resolve_close with a request number. destroy bypasses cancellation. quit requests closes newest first. Cancellation stops further requests without restoring closed windows. App::take_events drains a shared 128-event history. Normal last-window closure produces WindowAllClosed, explicit quit skips it. Single-window watch does not promise child windows or close interception. Full Electron quit hooks and animated placement are outside this subset.

## Window content and state

An entry accepts empty content, text, components or multiple siblings. The host supplies html and body. No main element is required. Static width, height and title on the outer template supply launch options. Attributes on the outer template belong to the document. When imported as a component, only its content is mounted. Put reusable styles and events on content elements. Imported fragments cannot implicitly forward attributes, listeners or structural directives.

Use `fn init(host: &app::Host) -> State` at the entry to choose compiled views before projection. Offline hosts can return NotReady. Imported components use mounted for host services. Each window starts its own worker and component instances. App::provide registers a service once per concrete type per run. App::shared retrieves its Arc. Plain services do not subscribe views.

BrowserWindow::post_message moves WindowMessage (Text, Bytes, Integer or Flag) between opener and child. Text and byte payloads are limited to 65536 bytes. Match WindowEvent::Message in take_events. See [Windows](../../examples/host-api/Windows.rv) and [ChildPanel](../../examples/host-api/ChildPanel.rv).

## Reactive state across windows

Keep selection and transient UI state in the local State. Put shared fields in a Rust store using `ruvue::app::Signal<T>`. Register it once with `app.provide(Arc::new(store))` and obtain it in other windows with `app.shared::<Store>()?`. See [subscriber](../../examples/host-api/Windows.rv) and [writer](../../examples/host-api/ChildPanel.rv).

- During a projected getter, `get()` clones the value and `snapshot()` returns an immutable Arc. Dependencies follow actual reads on each evaluation. Initialization, event handlers and ordinary reads outside projection do not subscribe.
- `set(value)` returns whether the value changed. Equality must be pure and may run repeatedly during contention. `update(|v| ...)` runs under the value lock and always publishes on return. Keep it short. The closure and its Clone and Drop implementations must avoid other locks, signal access and panics.
- `app::batch(|| ...)` delays notifications on the current thread until the outermost batch exits. Writes remain immediately visible. Group fields requiring atomic consistency into a single Signal.
- The first subscription reserves one notification slot from the view task limit. All components and rows share it. Exhaustion returns Busy during projection. The worker invalidates affected fields and reads the latest values. Unmount releases subscriptions. Use WindowMessage for commands that require individual delivery.
