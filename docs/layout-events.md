# Layout observations

Use a window resize listener for changes to the viewport. For an element,
observe its border box or its intersection with the viewport. A position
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
    let Some(observer) = node.observe(app::ObservationKind::Resize) else { return };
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

## TypeScript and JavaScript

```ts
import { document } from "ruvue/host"
const status = ref("")
const sizes = new document.defaultView.ResizeObserver(([entry]) => {
    const size = entry.borderBoxSize[0]
    status.value = size.inlineSize + " x " + size.blockSize
})
function start() {
    const node = document.getElementById("box")
    if (node) sizes.observe(node)
}
function stop() { sizes.disconnect() }
```

During setup use `document.defaultView.requestAnimationFrame(start)` to wait
for the first viewport. Observe a replacement node again even if its ID is
unchanged. Offline tests must advance the clock for a subsequent frame.
A previously observed box that disappears reports zero size once.
Unloading the component releases outstanding subscriptions and callbacks.

## Scope and verification

The sealed API exposes border box sizes and viewport-root intersections.
Content boxes, device pixel boxes and custom intersection roots remain
outside the public contract. Accurate offscreen measurements require
Ruvis capabilities `layout-boxes` and `intersection-geometry` revision 1.
The pinned Ruvis 0.2.6 manifest declares both capabilities.

Run [the lifecycle scenario](../crates/ruvue-backend-ruvis/tests/fixtures/layout-events/layout.json)
from its directory with
`ruvue test App.rv --scenario layout.json --ruvis-path <renderer> --engine quickjs --scale 1 --json`.
Repeat with V8 and at scale 2. Run `python tools/m35/clip.py <cli>` with
`RUVIS_PATH` set to the same renderer to check ancestor clipping at three scales.
