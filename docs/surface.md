# Native presentation and layout

[简体中文](surface.zh-CN.md) · [Native Bridge](native-bridge.md) · [Layout events](layout-events.md) · [Example](../examples/surface/App.rv)

## Presentation boundary

Both transports use the same empty `<surface :source="preview" />` element. The application or a library produces the content. It owns scene state, layer operations, hit testing, drawing, media decoding, playback, clocks, editing history and persistence. Expose those operations through ordinary [native exports](native-bridge.md). They do not belong to SurfaceSource.

| Transport | Input | Composition |
|---|---|---|
| window | A third-party presenter attached to a host-owned Windows child | Independent native stacking and input |
| bitmap | Finished straight-alpha RGBA8 frames in CPU memory | Ruvis scene composition and offline snapshots |

Ruvue binds a session-owned source and schedules presentation. Ruvis fits, clips, composites and presents it. CSS and application events remain available to the surrounding UI. A bitmap can come from a software renderer, a decoder or GPU readback. The transport never selects a codec, changes the producer resolution or requires a graphics engine. Ruvue does not read pixels back from a native child window.

## Bitmap source

```rust
use ruvue::surface::SurfaceSource;

#[ruvue::export]
pub fn preview() -> Result<SurfaceSource, String> {
    let (source, writer) = SurfaceSource::bitmap();
    writer.submit(2, 1, vec![30, 80, 200, 255, 30, 80, 200, 128])?;
    Ok(source)
}
```

Bind `const picture = preview()` to `<surface :source="picture" />`. The [bitmap example](../examples/bitmap/App.rv) stores a writer in a separate application object. A button calls a Rust function that replaces the pixels without changing the source or sending bytes through JavaScript. The [remount example](../examples/bitmap-toggle/App.rv) submits one frame and restores it after toggling the surface.

- Submit owned, tightly packed, top-to-bottom RGBA8 with straight alpha. Width and height must be positive, their product at most 32,000,000, and the buffer exactly four bytes per pixel. Invalid submissions leave the previous frame intact.
- A source retains the latest frame. Ruvis takes ownership of the submitted vector and premultiplies pixels in chunks. The source and renderer then share a bitmap handle for remounts. Reserve only the capacity needed for the frame. In-flight frames and compositor allocations can coexist. Queue depth is bounded, with no per-frame delivery or end-to-end zero-copy guarantee.
- Clone the writer for a worker. The first pending frame requests a redraw. Further writes before consumption replace the pending frame without queuing extra wakeups. The host drains before rendering, independently of JS state changes. Offline tests drain synchronously on paint. Producer speed and cancellation remain application concerns.
- The writer is weak. Submitting after the source is released returns an error. Unmounting removes the subscriber. The retained frame can be shown again on remount while the source lives. A source has at most one mounted consumer.
- Intrinsic size follows the frame unless overridden by a Rust hint or paired element dimensions. Bitmap content supports UI overlays, group opacity, rounded clipping and transforms. Input coordinates describe geometric coverage. Rounded corners and per-pixel alpha require application hit testing.

## Window source

A `surface` is a native Ruvue element. The Rust adapter describes a source. The host creates the target when the element mounts. The application never has to reconstruct the surrounding layout, multiply by DPI, enumerate windows or move a child window.

```rust
use ruvue::surface::SurfaceSource;

#[ruvue::export]
pub fn create_preview() -> SurfaceSource {
    SurfaceSource::window(|target| match target {
        Some(target) => eprintln!("Attach to {}", target.hwnd()),
        None => eprintln!("Release the presenter"),
    }).with_intrinsic_size(1920, 1080)
}
```

```vue
<script setup lang="ts">
import { create_preview } from "./preview.rs"
const preview = create_preview()
</script>
<template>
  <window class="root">
    <surface class="stage" :source="preview" />
  </window>
</template>
<style scoped>
.root { display: flex; }
.stage { flex: 1; min-width: 0; min-height: 0; object-fit: contain; object-position: center; }
</style>
```

The example logs the lifecycle. A real adapter starts its presenter against the supplied child HWND on the worker, returns promptly, and stops presenting before the detach callback returns. Keep state inside the closure. An adapter that needs session events can accept the injected Context. Never send window handles or frames through JavaScript. A cloned target can become invalid. Check `is_alive()` and release resources on detach. The application owns external processes and must handle their errors and termination.

Create a synchronous source once in setup. Bind a named constant, or select between constants with a boolean ref as in `:source="enabled ? preview : null"`. Null detaches. Use a distinct source per simultaneous mount. The bridge checks the opaque object and resolves it in the current session. Source changes and remounts replace targets. Layout changes retain the presenter. Use `v-show` for temporary hiding and `v-if` for removal. Do not dispose a source while bound.

## Geometry and ownership

- Ruvue compiles the element, source binding, styles and layout notifications. An empty element requires `:source`. Use CSS to size the box. Optional paired positive `width` and `height` attributes describe intrinsic content, overriding the Rust hint. Both can bind to numeric refs. A window without a hint follows the available content extent.
- Ruvis owns layout, the associated host window, child lifetime, clipping and scaling. Fit is computed in the content box after border and padding. CSS `object-fit` supports fill (default), contain, cover, none and scale-down. Position defaults to the center. Changing the fitted target leaves the producer in control of its output resolution.
- `SurfaceTarget::layout()` reports logical content, fitted and clip rectangles as x, y, width, height, the scale, visibility, intrinsic extent, physical pixels and child-local clip. Physical edges round independently. A presenter fills the fitted target without a second aspect fit. `host_to_source` and `source_to_host` reject points outside visible content.
- For script measurement use [ResizeObserver](layout-events.md) on div or surface. It reports the logical border box. Automatic sizing works without a script listener.
- Windows desktop presentation requires Ruvis surface-hwnd v1. Offline geometry requires surface-layout v1. Use a matching Ruvis checkout for the CLI and the same dependency revision throughout the Cargo graph. Offline tree reports geometry only. Native presenters run on desktop. A child window has separate stacking and input ownership. Window sources reject opacity, transforms and rounded clipping on the active element or ancestor chain when mounted or restyled. Use a bitmap for overlapping in-scene popups. Headless screenshots omit external pixels. There is no Canvas 2D or DOM context.

## Bitmap verification

Use matching Ruvis `surface-bitmap` and `surface-diagnostics` v1 implementations. Run `ruvue tree examples/bitmap/App.rv --json` and `ruvue test examples/bitmap/App.rv --scenario examples/bitmap/smoke.json --json`. Repeat with both engines and 1× and 2× scale. Verify the independent overlay, alpha blending and last-frame restoration.

The tree reports `surface` geometry and `surfaceDiagnostics`. Visibility describes the presentable area before later siblings. `overlap` indicates possible intersection. `occluded` requires a single later opaque rectangular panel covering the entire visible area. A false value cannot prove every pixel is visible. Inspect `clipped`, `rounded`, `transformed` and `translucent` separately.
