# Layout events

Observe element size with ResizeObserver. Use the window resize event for
window changes and IntersectionObserver for rectangular intersections.
Position-only changes do not notify a size observer. Read an element
snapshot when you need its last committed logical bounds.

## Rust

[Observe.rv](../tools/events/Observe.rv) shows a component-owned task.
Register after the target is mounted, for example in a button handler.

```rust
fn start(&mut self, tasks: &mut Tasks<Self>) {
    let Some(node) = tasks.host().reference("box") else { return };
    let observer = tasks.resize_observer("sizes", |state, entries, _| {
        let [w, h] = entries[0].boxes.border_size;
        state.status = format!("{w} x {h}");
    }).expect("requires layout-boxes 1");
    assert!(observer.observe(&node, app::ResizeBox::BorderBox));
}
```

Use `tasks.cancel("sizes")` to dispose that registration. No JavaScript
runtime is required.

## TypeScript and JavaScript

```vue
<script setup lang="ts">
import { afterFrame, elements, ResizeObserver } from "ruvue/host"
const status = ref("Waiting")
const observer = new ResizeObserver(([entry]) => {
    const size = entry.borderBoxSize[0]
    status.value = size.inlineSize + " x " + size.blockSize
})
afterFrame(() => observer.observe(elements("box")[0], {box:"border-box"}))
</script>
<template>
  <window>
    <div id="box" style="width:80px;height:24px"/>
    <text>{{ status }}</text>
  </window>
</template>
```

The host helper `afterFrame` registers a one-shot callback after publishing
a frame snapshot. Calling its returned function cancels the callback.
An unmounted component releases its callbacks and observations. Observe
a newly mounted replacement again even if the id is unchanged.

The default box is content-box. You can also request border-box or
device-pixel-content-box. The logical origin of contentRect is relative
to the padding edge. Use `entry.target.snapshot()?.bounds` for the last
logical border box including position. Hidden elements have zero sizes.
Desktop notifications run asynchronously after presentation. Avoid
feedback loops that resize the observed box on every delivery. Offline
commands fail if updates do not settle within 64 passes.

## Verification

Use a renderer exposing layout-boxes revision 1. The registry version
0.2.3 lacks this capability. The [scenario](../crates/ruvue-backend-ruvis/tests/fixtures/layout-events/layout.json)
checks initial delivery, unchanged geometry, resizing, visibility, child
components and remounting. Run from its directory with
`ruvue test App.rv --scenario layout.json --ruvis-path <renderer> --engine quickjs --scale 1 --json`.
Repeat with V8 and at scale 2.
