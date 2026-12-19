# Native graphics

[简体中文](graphics.zh-CN.md) · [Docs](../README.md)

Use [the graphics fixture](../../apps/cli/tests/fixtures/rust/graphics/App.rv) to switch sources, pan, zoom, hide and remount. Give both viewports a CSS size.

```vue
<drawing class="box" :source="alternate ? second : first" aria-label="Artwork" @dblclick="pick"/>
<canvas class="box" :source="alternate ? blue : red"/>
```

- `canvas` accepts a Rust `CanvasSource` for recorded immediate commands. Redraw when the source changes.
- `drawing` uses `DrawingSource` for retained geometry. Keep the camera and hit testing in the same coordinate system. Use the Rust API to create shapes.
- `surface` presents externally produced frames. See the [producer example](../../examples/surface) and [texture requirements](../m19-texture.md). A texture tree verifies geometry only. Check actual pixels on the intended GPU host.

## Create and hit-test a shape

```sh
ruvue run apps/cli/tests/fixtures/rust/graphics/App.rv --watch
```

```vue
<script lang="rust">
use ruvue_runtime::graphics::{CanvasSource, DrawingSource, Path};
struct State {
    picked: String,
    first: DrawingSource,
    second: DrawingSource,
    red: CanvasSource,
    blue: CanvasSource,
    mounted: bool,
    visible: bool,
    alternate: bool,
}
fn init() -> State {
    let red = Path::rect([8., 8., 24., 24.], 0xd13042).unwrap();
    let blue = Path::rect([8., 8., 24., 24.], 0x1278cb).unwrap();
    let mut first = DrawingSource::default();
    let mut second = DrawingSource::default();
    first.set(1, red.clone());
    second.set(u64::MAX, blue.clone());
    State {
        first, second, picked: "none".into(), red: CanvasSource::new([red]), blue: CanvasSource::new([blue]),
        mounted: true, visible: true, alternate: false,
    }
}
impl State {
    fn pick(&mut self, id: String, x: f64, y: f64) {
        self.picked = format!("{id} at {x:.1},{y:.1}");
    }
    fn swap(&mut self) { self.alternate = !self.alternate; }
    fn hide(&mut self) { self.visible = !self.visible; }
    fn toggle(&mut self) { self.mounted = !self.mounted; }
    fn zoom(&mut self) { self.second.camera([40., 0.], 2.); }
    fn pan(&mut self) { self.second.camera([40., 0.], 1.); }
}
</script>
```

1. Double-click inside the red square in the upper drawing. The result includes shape ID 1 and local coordinates. The lower canvas replays the recorded path.
2. Swap to blue before Pan or Zoom. Both actions change the second camera. Double-click the moved shape and check that its ID stays the same. Keep the ID as a string to preserve all 64 bits.
3. Hide twice to test visibility. Mount twice to remove and recreate the views. The parent still owns both sources. Drop the owner when you no longer need them.
4. For external frames inspect [the producer](../../examples/surface/preview.rs) and [the binding](../../examples/surface/App.rv). Compare producer dimensions with `@layout` after resizing. Check actual pixels and device fallback separately before claiming GPU rendering.
