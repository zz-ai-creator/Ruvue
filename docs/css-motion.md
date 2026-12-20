# CSS animation and transitions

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
    <button @click="toggle">Toggle</button>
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

The default renderer is Ruvis 0.2.2 or later in the 0.2 series with `motion-tracks = 1`. The CLI and Cargo build helper both enable tracks by default. Use `--ruvis-path` only to test an explicit local renderer.

```powershell
ruvue run examples/motion/App.rv --watch
ruvue render examples/motion/Tracks.rv --advance-ms 500 --output tracks.png
```

## Scope

- [App.rv](../examples/motion/App.rv) demonstrates rotation, a segmented fade and a reversible transition. Use from, to, percentages and comma lists in `@keyframes`. Each property gets its own track with missing endpoints taken from the underlying style. Easing includes linear, standard ease curves and cubic-bezier.
- Use animation and transition shorthands or longhands. Timelines support delay, finite or infinite iterations, direction, fill, pause and multiple layers. Later animations win on overlapping properties. Interrupted transitions start at the current sample. Matching animations keep elapsed time across edits. Hidden or removed nodes release tracks and remounting restarts them.
- [Tracks.rv](../examples/motion/Tracks.rv) and [tracks.css](../examples/motion/tracks.css) cover colors, per-edge border colors, outer shadows, three-stop gradients, dimensions, spacing, travel and morphing. Use explicit lengths or percentages for layout. Morphs require matching contour counts, closure and cubic segment counts. Use one motion contour with `offset-anchor: 0 0` and percentage distance. Tangent rotation is optional.
- Transforms are 2D. Lists preserve order and require compatible corresponding functions for interpolation. Complex subtrees can fall back to software. CSS background images switch at the eased midpoint between keyframes. Ordinary transitions skip discrete image changes. Animated opacity uses compositor quantization. Set `RUVUE_ANIMATED_OPACITY=native` before launching to compare the renderer’s native rounding. Static opacity stays unchanged. See [validation notes](css-motion-plan.zh-CN.md).

## Explicit animation inheritance

Animations do not inherit by default. Use `.child { animation: inherit; animation-duration: 4s; }` to copy the parent settings and override the duration. The child runs its own timeline and resolves keyframe variables on itself. Inheriting only the name leaves the duration unchanged. At the root, inheritance uses initial values.

For animation properties, `initial` and `unset` reset the affected values. Use `revert-layer` to roll back the current layer or `revert` to roll back the current origin. Each global keyword must occupy the entire declaration value. Unknown keyframe names still produce diagnostics.
