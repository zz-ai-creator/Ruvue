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

Full tracks require Ruvis with the ui feature and `motion-tracks = 1`. Tests use local candidates ruvis 0.2.2 and ruvis-gles 0.2.1. The default registry renderer 0.2.1 retains the legacy loops and transitions. Use the CLI built from this branch with a compatible renderer. For a Cargo application patch both package paths and set `RUVUE_MOTION_TRACKS=1` for prepare and build.

```powershell
$env:RUVIS_PATH = (Resolve-Path ../Ruvis/crates/ruvis).Path
ruvue run examples/motion/App.rv --watch
ruvue render examples/motion/Tracks.rv --advance-ms 500 --output tracks.png
```

## Scope

- [App.rv](../examples/motion/App.rv) demonstrates rotation, a segmented fade and a reversible transition. Use from, to, percentages and comma lists in `@keyframes`. Each property gets its own track with missing endpoints taken from the underlying style. Easing includes linear, standard ease curves and cubic-bezier.
- Use animation and transition shorthands or longhands. Timelines support delay, finite or infinite iterations, direction, fill, pause and multiple layers. Later animations win on overlapping properties. Interrupted transitions start at the current sample. Matching animations keep elapsed time across edits. Hidden or removed nodes release tracks and remounting restarts them.
- [Tracks.rv](../examples/motion/Tracks.rv) and [tracks.css](../examples/motion/tracks.css) cover colors, per-edge border colors, outer shadows, three-stop gradients, dimensions, spacing, travel and morphing. Use explicit lengths or percentages for layout. Morphs require matching contour counts, closure and cubic segment counts. Use one motion contour with `offset-anchor: 0 0` and percentage distance. Tangent rotation is optional.
- Transforms are 2D. Lists preserve order and require compatible corresponding functions for interpolation. Complex subtrees can fall back to software. Continuous gradient interpolation differs from Chrome's discrete change. Path edges, fractional translation and some colors still differ at pixel level. See [validation notes](css-motion-plan.zh-CN.md).
