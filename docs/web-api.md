# Web APIs and native extensions

[简体中文](web-api.zh-CN.md) · [Docs](README.md) · [Host examples](guide/native-host.md)
Use `ruvue api --json` for the full inventory. Look up a member with `ruvue api Element.getBoundingClientRect --json`. Check its Rust binding, support level and timing before using it.

## URL and query parameters

Url parses addresses without file or network access. Use None for an omitted base. The constructor returns Result, parse returns Option and can_parse returns bool. search_params returns a live object. UrlSearchParams::new accepts a form-encoded string. Record and sequence constructors and iterators are outside the supported subset. The query below illustrates URL mutation only. Package resource references reject queries and fragments.

Use asset:///icons/logo.svg or /assets/icons/logo.svg for an image relative to the current package asset root. An authority such as icons in asset://icons/logo.svg is rejected. Font manifests recognize TTF and OTF. FontFace::new takes application bytes. A [resource provider](images.md) can also supply the face.

~~~rust
let url = ruvue::web::Url::new("../logo.svg", Some("asset:///icons/ui/"))?;
let params = url.search_params();
params.append("label", "a b");
assert_eq!(url.href(), "asset:///icons/logo.svg?label=a+b");
~~~

## Document fonts

Supply owned application bytes in an ordinary task. Use `font-family: BrandText` in CSS and `doc.fonts().delete(&face)?` to unregister. Membership uses object identity, preserved by cloning. Registration is acknowledged on the UI thread. Layout updates at the next presentation. Synchronous listeners can call `has` but mutations return `FontMutationDuringDispatch`.

Up to 16 faces per document, each with 1 byte to 16 MiB of data. Construction moves the buffer. Insertion decodes face zero through Skia and leaves membership unchanged on failure. Adding the same object again is idempotent. Another object with the same family yields `FontFamilyConflict`. Use up to 64 ASCII letters, digits or hyphens starting with a letter. Generic families, CSS reserved names, Arial and Consolas are excluded. Scene text and editors only. The constructor accepts bytes only. No Canvas synchronization, loading events or ready promise.

### Async fonts and CSS declarations

~~~css
@font-face {
  font-family: BrandText;
  src: url("asset:///fonts/Brand.ttf") format("truetype");
  font-weight: 400;
  font-style: normal;
  font-display: swap;
}
.title { font-family: BrandText, "Segoe UI", sans-serif; }
~~~

Top-level rules resolve paths relative to the declaring stylesheet. A family accepts non-overlapping weights (normal, bold, integers from 1 to 1000 or a pair of endpoints). Matching follows CSS Fonts weight order. A range clamps the automatic `wght` coordinate. Explicit `font-variation-settings` takes precedence. A text run shares its axes. Conflicting automatic coordinates across variable fallback families are diagnosed at compile time.

~~~css
@font-face {
  font-family: BrandVariable;
  src: url("./fonts/Brand.ttf") format("truetype"), url("./fonts/Backup.otf");
  font-weight: 100 900;
}
.heading { font-family: BrandVariable, sans-serif; font-weight: 650; }
~~~

Supply 1–8 ordered URLs per rule. Unsupported format hints are skipped. At least one TTF or OTF candidate must remain. Package paths must pass build checks. A read or decode failure advances to the next source. Success stops the search. External sources require an application Provider. Only normal style and swap display are supported. Conditional rules, `local()` and Unicode ranges are unsupported. Mounted styles trigger asynchronous reads. Fallback families apply during loading and on failure. Removing the last reference cancels pending work or unregisters the face. CSS reserves family names against manual registration. The combined limit is 16 faces per document.

Use `tasks.load_font(key, family, source, manifest, apply)` to acquire bytes in a Rust component. The latest job wins per key and unmounting cancels delivery. Pass the generated `ruvue_font_asset` lookup or `|_| None` for external URLs only. External sources require an application ResourceProvider. The callback receives `Result<FontFace, String>`. Explicit document registration decodes the acquired bytes.

~~~rust
fn install(doc: &ruvue::web::Document, bytes: Vec<u8>)
    -> Result<ruvue::web::FontFace, ruvue::web::WebError>
{
    let face = ruvue::web::FontFace::new("BrandText".into(), bytes)?;
    doc.fonts().add(&face)?;
    Ok(face)
}
~~~

## Element queries and geometry

Start with `tasks.host().document()` in a component action. Check `is_connected()` before using a retained element.

| Rust | Web name | Contract |
| --- | --- | --- |
| `get_element_by_id` | `getElementById` | First exact match in tree order. Missing values return `None`. |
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
| `class_list`, `computed_style` | `classList`, `getComputedStyle` | Live class tokens and a limited computed snapshot. See declaration ownership below. |

<!-- mounted-example -->
```rust
fn measured_width(element: &Element) -> Option<f64> {
    element.get_bounding_client_rect().map(|rect| rect.width)
}
```
<!-- mounted-example -->

## Events and lifetime

Call `prevent_default()` during dispatch to cancel a cancelable action. Stopping propagation is independent of cancellation. Declared component events go to the direct parent. See [input cancellation](../tools/events/BeforeValue.rv), [event forwarding](../tools/events/LiveParent.rv) and [synchronous dispatch](../tools/events/SyncDispatch.rv).

## Observations and scheduling

[Layout observations](layout-events.md) track size and intersection. Use `tasks.cancel` to cancel pending named callbacks. Window commands are queued, so a read after a write may reflect the previous frame. See the [native host examples](guide/native-host.md).

## Native Canvas batches

`Element::submit_canvas` transfers a `Vec<Paint>` in one request. With an owned Ruvis Canvas2D, use `ruvue::paint_canvas` to borrow a slice of commands and synchronize the scene yourself. The affine transform `[a,b,c,d,e,f]` maps a point to `(ax + cy + e, bx + dy + f)`. Canvas rotations take radians. DOMMatrix rotations take degrees.

## Verification

The [capabilities](reference/capabilities.json), [Rust member checks](../crates/ruvue-runtime/tests/web_members.rs) and [host scenarios](../tools/host-api.py) cover registration, types and interaction respectively.

## Declaration ownership

`element.class_list()` accepts one token per call to `add`, `remove` or `toggle(token, force)`. Only a single independent local `:class` token following any literals is mutable. A changed binding takes it back. Empty or ASCII-whitespace tokens fail validation. No arbitrary selector activation or replacement.

`element.style()` exposes the imperative opacity declaration only. Read with `get_property_value` and `get_property_priority`. Use `set_property("opacity", "50%", "important")` or an empty priority. Numbers in 0–1 and percentages in 0–100% serialize as numbers. An empty value removes before priority validation. Invalid values and priorities leave the declaration unchanged. `remove_property` returns its previous value. Other properties and competing dynamic opacity or string style bindings return `NotSupportedError`. Static template rules remain in the cascade. Use `computed_style()` for their resolved effect. Unmount and template replacement discard overrides.
