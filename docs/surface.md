# Native presentation and layout

[简体中文](surface.zh-CN.md) · [Window](../examples/surface/App.rv) · [Bitmap](../examples/bitmap/App.rv) · [Remount](../examples/bitmap-toggle/App.rv)

## Rust components

Keep a `SurfaceSource` in Rust state. Bind a field with `<surface :source="picture" />` or select between two fields using a conditional expression. The compiler checks the source type. The host resolves it through the current session’s GraphicsPort.

```vue
<script lang="rust">
use ruvue_runtime::surface::SurfaceSource;
use ruvue_runtime::surface::BitmapWriter;
struct State {picture:SurfaceSource,writer:BitmapWriter,visible:bool}
fn init()->State {
 let (picture,writer)=SurfaceSource::bitmap();
 writer.submit(64,36,[16,128,192,255].repeat(64*36)).unwrap();
 State{picture,writer,visible:true}
}
impl State {
 fn replace(&mut self){self.writer.submit(32,32,[255,0,0,128].repeat(32*32)).unwrap();}
 fn toggle(&mut self){self.visible=!self.visible;}
}
</script>

<template>
  <window title="Bitmap output" width="320px" height="240px" class="page">
    <div class="stage">
      <surface v-if="visible" :source="picture" class="picture" />
      <div class="overlay" />
    </div>
    <div class="bar">
      <button @click="replace()">Publish</button>
      <button @click="toggle()">Toggle</button>
    </div>
  </window>
</template>
```

Submit tightly packed top-down straight-alpha RGBA8 frames with positive dimensions up to 32 million pixels. A writer holds a weak reference. The latest pending frame replaces any older pending frame. One reader can subscribe at a time. Remounting a live source reuses the retained frame. Stop producer threads when the component is released.

## Window source

Create the source with `SurfaceSource::window`. Start presentation on `Some(target)` and release child window resources on `None`. A target clone cannot extend the window lifetime. Use a bitmap for opacity, transforms, rounded clipping or overlapping UI. Offline rendering can verify layout but cannot capture external window contents.

## Geometry and ownership

- Ruvue compiles the element, source binding, styles and layout notifications. An empty element requires `:source`. Use CSS to size the box. Optional paired positive `width` and `height` attributes describe intrinsic content, overriding the Rust hint. Both can bind to numeric fields. A window without a hint follows the available content extent.
- Ruvis owns layout, the associated host window, child lifetime, clipping and scaling. Fit is computed in the content box after border and padding. CSS `object-fit` supports fill (default), contain, cover, none and scale-down. Position defaults to the center. Changing the fitted target leaves the producer in control of its output resolution.
- `SurfaceTarget::layout()` reports logical content, fitted and clip rectangles as x, y, width, height, the scale, visibility, intrinsic extent, physical pixels and child-local clip. Physical edges round independently. A presenter fills the fitted target without a second aspect fit. `host_to_source` and `source_to_host` reject points outside visible content.
