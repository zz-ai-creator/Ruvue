# CSS animation and transitions

For an imperative Rust effect, pass `app::AnimationFrames::RotateDegrees(vec![0., 90.])` or
`app::AnimationFrames::Opacity(frames)` and `app::AnimationOptions { duration_ms: 150, fill: app::AnimationFill::Forwards }`
to `element.animate_with_options`. Rotation replaces the CSS transform list. Both tracks take
2–128 equally spaced finite values with linear interpolation. Opacity must be in 0–1.
Keep the returned handle while the effect is needed. `finish()` seeks just that clock to its end,
`play()` restarts a finished effect, and cancellation or dropping the handle restores the base style.
The default fill is `None`. This API requires Ruvis `motion-finish` revision 1.

Keep state in the component and express timing in CSS. Reverse at 80ms and the tile returns from 8px in 80ms. To use TypeScript, replace only the Rust script with the second block.

```html
<script lang="rust">
#[derive(Default)]
struct State { active: bool }
impl State {
    fn toggle(&mut self) { self.active = !self.active; }
}
</script>
<template>
  <window>
    <button @click="toggle()">Toggle</button>
    <div class="tile" :class="{ on: active }" />
  </window>
</template>
<style>
.tile { width: 40px; height: 24px; background: #0055ff;
        translate: 0px; transition: translate 200ms linear; }
.tile.on { translate: 20px; }
@media (prefers-reduced-motion: reduce) {
  .tile { transition: none; }
}
</style>
```

```html
<script setup lang="ts">
const active = ref(false)
function toggle() { active.value = !active.value }
</script>
```

## Requirements

The pinned Ruvis 0.2.6 renderer requires `motion-tracks = 1` and `motion-translate3d-zero = 1`. The CLI and Cargo build helper both enable tracks by default. Use `--ruvis-path` only to test an explicit local renderer.

```powershell
ruvue run examples/motion/App.rv --watch
ruvue render examples/motion/Tracks.rv --advance-ms 500 --output tracks.png
```

## Position and motion on the same element

Use `transform: translate3d(12px, 0, 0)` for the base position and animate `translate` independently. The first two coordinates accept the same lengths and percentages as `translate()`. The third accepts zero or a zero length. Percentages and nonzero depth are unsupported. The operation remains distinct even at the identity. A transform on the parent belongs to that parent. `will-change` remains a separate hint. No particular raster cache or GPU layer is guaranteed. Regenerate the host and view together for RVUI v11.

```css
.panel {
  transform: translate3d(12px, 0, 0);
  animation: enter 400ms ease-out both;
}
@keyframes enter {
  from { translate: 0 10px; opacity: 0; }
  to { translate: 0 0; opacity: 1; }
}
```

## Scope

- [App.rv](../examples/motion/App.rv) demonstrates rotation, a segmented fade and a reversible transition. Use from, to, percentages and comma lists in `@keyframes`. Each property gets its own track with missing endpoints taken from the underlying style. Easing includes linear, standard ease curves and cubic-bezier.
- Use animation and transition shorthands or longhands. Timelines support delay, finite or infinite iterations, direction, fill, pause and multiple layers. Later animations win on overlapping properties. Interrupted transitions start at the current sample. Matching animations keep elapsed time across edits. Hidden or removed nodes release tracks and remounting restarts them.
- [Tracks.rv](../examples/motion/Tracks.rv) and [tracks.css](../examples/motion/tracks.css) cover colors, per-edge border colors, outer shadows, three-stop gradients, dimensions, spacing, travel and morphing. Use explicit lengths or percentages for layout. Morphs require matching contour counts, closure and cubic segment counts. Use one motion contour with `offset-anchor: 0 0` and percentage distance. Tangent rotation is optional.
- Transforms are 2D. Lists preserve order and require compatible corresponding functions for interpolation. Complex subtrees can fall back to software. CSS background images switch at the eased midpoint between keyframes. Ordinary transitions skip discrete image changes. Animated opacity uses compositor quantization. Set `RUVUE_ANIMATED_OPACITY=native` before launching to compare the renderer’s native rounding. Static opacity stays unchanged. See [validation notes](../tools/motion/README.md).

## Explicit animation inheritance

Animations do not inherit by default. Use `.child { animation: inherit; animation-duration: 4s; }` to copy the parent settings and override the duration. The child runs its own timeline and resolves keyframe variables on itself. Inheriting only the name leaves the duration unchanged. At the root, inheritance uses initial values.

For animation properties, `initial` and `unset` reset the affected values. Use `revert-layer` to roll back the current layer or `revert` to roll back the current origin. Each global keyword must occupy the entire declaration value. Unknown keyframe names still produce diagnostics.
