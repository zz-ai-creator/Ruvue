# Web APIs and native extensions

[简体中文](script-api.zh-CN.md) · [Docs](README.md) · [Host examples](guide/script-host.md)

Use `ruvue api --json` for the inventory and `ruvue api querySelector --json` for one member. Check the owner, timing, VM requirement and limitations before using a browser interface. A missing Rust mapping means there is no direct Rust member. See the [TypeScript declarations](../types/ruvue.d.ts) and [event types](reference/events.md).

Use `ruvue api Element.getBoundingClientRect --json` to inspect one entry in the `contracts` map. Use `Document.querySelector` or `Element.querySelector` to select the search root. Check `contractVersion`, `contractLevels` and the separate `unsupported` list. The examples below read the last committed layout in a Rust callback or a TypeScript setup script.

<!-- mounted-example -->
```rust
fn measured_width(element: &WebElement) -> Option<f64> {
    element.get_bounding_client_rect().map(|rect| rect.width)
}
```

```ts
import type { WebElement } from "ruvue/host"
function measuredWidth(element: WebElement): number | undefined {
  return element.getBoundingClientRect()?.width
}
```
<!-- mounted-example -->

## Find and update an element

Rust starts at `tasks.host().document()` without a VM. JS and TS setup scripts can use `document`, `window`, `EventTarget`, geometry constructors and timers directly. Explicit host imports still use the same scope. Query after mounting and check for missing elements.

Use `ruvue capabilities --json` → `scriptHost.webGlobals` for the supported names. TypeScript's browser library declares additional APIs. For the Ruvue subset use `import type { WebGlobals } from "ruvue/host"`. In a component, the bare bindings and its scoped `globalThis` route to the component's own listeners and timers. `self === window` and `window === document.defaultView`. The VM global object is separate from the window. Native commands still require their module.

`Event.srcElement` follows `target`. Setting `returnValue` to false uses the same cancellation rules as `preventDefault()`. `initEvent()` ignores reinitialization during dispatch. Matrix entries m11 through m44 expose the read-only 4×4 representation of a 2D transform. Canvas accepts #rgb, #rrggbb and comma-separated rgba with integer channels for solid fills and strokes. `createImageData(existing)` allocates blank pixels of the same size. See the [pinned WPT subset](../tools/wpt/README.md).

| Rust | JS / TS | Contract |
| --- | --- | --- |
| `get_element_by_id` | `getElementById` | First exact match in tree order. Missing values return `None` or `null`. |
| `query_selector`, `query_selector_all` | `querySelector`, `querySelectorAll` | Element queries exclude the receiver. The result list is a static snapshot in tree order. |
| `matches`, `closest` | `matches`, `closest` | The ancestor search starts with the receiver. |
| `is_same_node`, `is_connected` | `isSameNode`, `isConnected` | Reordering retains identity. Remounting creates a new instance. |
| `get_bounding_client_rect` | `getBoundingClientRect` | Latest pre-transform layout in logical viewport pixels. May be absent. Reading does not force layout. |
| `selected_overlay_candidate` | `selectedOverlayCandidate` | Ruvue host extension. Returns the last visible ordered placement after layout, or null. Read the zero-based index, physical side and alignment before shifting. See [placement](language.md). |
| `overlay_geometry` | `overlayGeometry` | Optional effective anchor, shifted bounds and physical side of the most recent visible layout. Both rectangles use viewport CSS pixels before pixel snapping. |
| `scroll_width` | `scrollWidth` | Read-only integer CSS pixels from the last layout, including padding and horizontal overflow. A mounted element without a box returns 0. An unavailable renderer measurement returns None or null. |
| `scroll_height` | `scrollHeight` | Read-only integer CSS pixels from the last layout, including padding and vertical overflow. A mounted element without a box returns 0. An unavailable renderer measurement returns None or null. |
| `focus`, `blur`, `active_element` | `focus`, `blur`, `activeElement` | Focus operations return a boolean. Only the focused control can release focus. |
| `scroll_to`, `scroll_by`, `scroll_into_view` | `scrollTo`, `scrollBy`, `scrollIntoView` | Logical pixels. Fully clipped targets can limit precise alignment. |
| `set_selection_range` | `setSelectionRange` | UTF-16 offsets. A boundary inside a grapheme may fail. Password fields restrict reads. |
| `class_list`, `computed_style` | `classList`, `getComputedStyle` | Read-only class view and a limited set of computed properties. |

Blur cancels provisional IME text. Selection offsets use UTF-16 and respect native grapheme boundaries. Non-finite scroll coordinates become zero. Mounted elements without a CSS box return an empty rectangle.

For example, try `button.primary` before composing a longer selector. Unsupported selectors produce `UnsupportedSelector` in Rust or `RangeError` in script. Distinguish this from a valid query with no matches. A successful UI command does not guarantee that the next frame has painted.

## Events and cleanup

JS and TS expose `new DOMException(message, name)`. The defaults are an empty message and the name `Error`. Calling `abort()` or `abort(undefined)` creates an `AbortError` (20). Timeouts use `TimeoutError` (23). Other explicit values pass through unchanged. The first reason is shared by `signal.reason` and `throwIfAborted()`.

In Rust, import `ruvue::events::{AbortController, DomException}`. Call `abort()` or `abort_with_reason(DomException::new("stop", "AbortError"))`. Both `signal.reason()` and `signal.throw_if_aborted()` borrow the same first exception. Rust accepts a typed `DomException` as the custom reason.

During a synchronous listener, `getAttribute` and `hasAttribute` read the latest mounted attributes. Supported names include `id`, `class`, `placeholder`, `disabled`, `tabindex`, `role` and button `name` and `value`. An absent placeholder returns null in scripts and None in Rust. An empty placeholder returns an empty string. See [Placeholder](../tools/events/Placeholder.rv).

- For synchronous Rust cancellation, receive the active event in a [template handler](../tools/events/Snapshot.rv). A Rust `Subscription` from `add_event_listener` delivers notifications through `drain` after dispatch. Remove it with `remove_event_listener` or drop it.
- Script `addEventListener` runs during dispatch. Remove a listener with the same target, event name, callback identity and capture flag. Only a non-passive listener can prevent a cancelable default action. See [registration and removal](../tools/events/PlatformListenerJS.rv).
- Each target takes a fresh listener snapshot for each phase. Removal takes effect immediately. A listener added during capture can run in a later phase of the same dispatch. A function receives the current target as `this`. An object's `handleEvent` receives the object as `this`.
- Call `controller.abort()` to remove listeners registered with its signal. Dispatching a synthetic `abort` event on the signal only notifies listeners. It leaves `aborted` unchanged. The signal remains an event target after cancellation. See [dispatch and cancellation](../tools/events/DispatchJS.rv).
- `dispatchEvent` reports whether the event escaped cancellation. Synthetic events are untrusted. After dispatch the active path is empty and `currentTarget` is null. Component emissions do not bubble through the DOM. See [component forwarding](../tools/events/ControlledField.rv).

## Timing and ownership

| Need | Choose | Boundary |
| --- | --- | --- |
| Observe geometry | `ResizeObserver` or `IntersectionObserver` | Read delivered records after layout. Disconnect when finished. |
| Schedule one frame | `requestAnimationFrame` | Script delivery can follow painting. Advance offline time with positive `advanceMs`. Cancel unused requests. |
| Schedule delayed work | Rust `Tasks` or script `ruvue/timers` | Release component-owned work on unmount. |
| Measure execution | `performance.mark` and `performance.measure` | Use the window's monotonic clock. |
| Draw or export pixels | [Canvas and graphics](guide/graphics.md) | Check the supported 2D operations and pixel limits in the matching CLI. |
| Manage desktop windows, drawing picks or virtual collections | [Native host extensions](guide/script-host.md) | Track request tickets separately from DOM events. Consume each result once. |

[Layout observations](layout-events.md) covers JavaScript and TypeScript. Both can select content, border or device-pixel content boxes, use a local element as an intersection root and apply positive or negative margins. Check for optional measurements before using them.

For detailed limits on matrices, observers, animation and canvas operations see the [implementation notes in Chinese](script-api.zh-CN.md).

## Native Canvas batches

Standard calls remain synchronous. After acquiring a 2D context, JS and TS can call canvas.native.submitCanvas(["begin", {move:[0,0]}, {line:[10,10]}, "stroke"]). The extension accepts 1 to 128 CanvasStep entries. Commands share the current state and path, execute in order and synchronize the scene at most once. Invalid commands, nonfinite coordinates and invalid counts return false before drawing. A successful call allows immediate readback. The separate native.canvas full-frame ticket API cannot be mixed with a 2D context.

Rust WebElement::submit_canvas moves a Vec<Paint> in one request. For a caller-owned Ruvis Canvas2D, ruvue::paint_canvas borrows a slice and draws directly without a VM or queue. The caller controls scene synchronization.

## Canvas coordinates and drawing

`viewport()?.scale` gives physical pixels per logical scene unit. Use the scene scale for subpixel point conversion and the window's `devicePixelRatio` for display information. Native drawing surfaces round logical extents multiplied by scale up to whole pixels. Web Canvas rounds its untransformed logical size once at context creation. ImageData addresses backing pixels independently of DPI and the current transform.

Rust and JS/TS use `[a,b,c,d,e,f]` for `(ax + cy + e, bx + dy + f)`. Canvas postmultiplies transforms and rotates in radians. DOMMatrix rotation uses degrees. Eligible consecutive opaque, pixel-aligned fills share a Skia surface wrap within a batch. State changes preserve order. Recording, clipping, shadows and fractional edges retain path rendering.
