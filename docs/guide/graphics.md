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
