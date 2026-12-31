# Layout observations

Use a window resize listener for changes to the viewport. For an element,
observe its size or intersection with a root. A position
change alone does not notify a size observer. Read the current logical
coordinates with `getBoundingClientRect()` or `get_bounding_client_rect()`.

## Rust

Register once the element exists. The task owns its observer. Cancelling
the task drops the subscription. The example uses a string field named
`status` on the component state.

```rust
fn start(&mut self, tasks: &mut Tasks<Self>) {
    let document = tasks.host().document();
    let Some(node) = document.get_element_by_id("box") else { return };
    let Some(observer) = node.observe(app::ObservationKind::BorderBox) else { return };
    tasks.on_web_ready("box-size", &[ruvue_runtime::tasks::WebSource::Layout], move |state| {
        if let Some(rect) = observer.take_record().and_then(|e| e.rect) {
            state.status = format!("{} x {}", rect.width, rect.height);
        }
    }).unwrap();
}
fn stop(&mut self, tasks: &mut Tasks<Self>) {
    tasks.cancel("box-size");
}
```

For thresholds and clipping see [the Rust intersection example](../tools/events/Intersect.rv).

## Scope and verification

Rust `ObservationKind::Resize` tracks the content box when available and
falls back to the border rectangle. `BorderBox` and `DevicePixelContentBox`
select the border and device-pixel content sizes respectively.

Accurate offscreen measurements require
Ruvis capabilities `layout-boxes` and `intersection-geometry` revision 1.
The pinned Ruvis 0.2.6 manifest declares both capabilities.
