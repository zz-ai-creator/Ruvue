# Web APIs and native extensions

[简体中文](script-api.zh-CN.md) · [Docs](README.md) · [Host examples](guide/script-host.md)

Use `ruvue api --json` for the inventory and `ruvue api querySelector --json` for one member. Check the owner, timing, VM requirement and limitations before using a browser interface. A missing Rust mapping means there is no direct Rust member. See the [TypeScript declarations](../types/ruvue.d.ts) and [event types](reference/events.md).

## Find and update an element

Rust starts at `tasks.host().document()` without a VM. Scripts import `document` from `ruvue/host` and access its window through `document.defaultView`. Query after mounting and check for missing elements.

| Rust | JS / TS | Contract |
| --- | --- | --- |
| `get_element_by_id` | `getElementById` | First exact match in tree order. Missing values return `None` or `null`. |
| `query_selector`, `query_selector_all` | `querySelector`, `querySelectorAll` | Element queries exclude the receiver. The result list is a static snapshot in tree order. |
| `matches`, `closest` | `matches`, `closest` | The ancestor search starts with the receiver. |
| `is_same_node`, `is_connected` | `isSameNode`, `isConnected` | Reordering retains identity. Remounting creates a new instance. |
| `get_bounding_client_rect` | `getBoundingClientRect` | Latest pre-transform layout in logical viewport pixels. May be absent. Reading does not force layout. |
| `focus`, `active_element` | `focus`, `activeElement` | Check the operation result and the window's actual focus. |
| `scroll_to`, `scroll_by`, `scroll_into_view` | `scrollTo`, `scrollBy`, `scrollIntoView` | Logical pixels. Fully clipped targets can limit precise alignment. |
| `set_selection_range` | `setSelectionRange` | UTF-16 offsets. A boundary inside a grapheme may fail. Password fields restrict reads. |
| `class_list`, `computed_style` | `classList`, `getComputedStyle` | Read-only class view and a limited set of computed properties. |

For example, try `button.primary` before composing a longer selector. Unsupported selectors produce `UnsupportedSelector` in Rust or `RangeError` in script. Distinguish this from a valid query with no matches. A successful UI command does not guarantee that the next frame has painted.

## Events and cleanup

- For synchronous Rust cancellation, receive the active event in a [template handler](../tools/events/Snapshot.rv). A Rust `Subscription` from `add_event_listener` delivers notifications through `drain` after dispatch. Remove it with `remove_event_listener` or drop it.
- Script `addEventListener` runs during dispatch. Remove a listener with the same target, event name, callback identity and capture flag. Only a non-passive listener can prevent a cancelable default action. See [registration and removal](../tools/events/PlatformListenerJS.rv).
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

[Layout observations](layout-events.md) explains a binding difference. JavaScript can select content, border or device-pixel content boxes, use a local element as an intersection root and apply positive or negative margins. The current TypeScript declarations expose only `observe(target)`, `borderBoxSize` on size entries and a null root.

For detailed limits on matrices, observers, animation and canvas operations see the [implementation notes in Chinese](script-api.zh-CN.md).
