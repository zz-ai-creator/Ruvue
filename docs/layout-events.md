# Layout events

Use `@layout` on a `div` or `surface` to report the element's border box to
a named setup function. A surface uses the same observer as a div and still
requires its native source. The event requires a QuickJS or V8 script host.

```vue
<script setup>
const size = ref('Waiting')
function measure(box) {
    size.value = box ? box.width + ' × ' + box.height : 'Hidden'
}
</script>

<template>
    <window width="480px" height="240px">
        <div class="stack">
            <div class="viewport" @layout="measure"/>
            <text>{{ size }}</text>
        </div>
    </window>
</template>

<style scoped>
.stack { display: flex; flex-direction: column; width: 100%; }
.viewport { width: 100%; height: 120px; }
</style>
```

## Coordinates and lifetime

- The first argument is a fresh `{ x, y, width, height }` record in logical
  pixels, relative to the window's client origin. It includes scrolling and
  popup placement. Coordinates precede transforms and device-pixel rounding.
  A partially clipped element reports the full box.
- A mounted element with no visible layout box reports `null`. This includes
  fully clipped elements and those hidden by `v-show`. Becoming visible again
  delivers the current box.
- A root script observing a keyed list can take the string row key as a
  second argument. Component listeners run on the owning mounted instance.
- The first completed frame of a mount delivers an initial sample. Subsequent
  frames report changes in any coordinate or visibility. Unchanged frames
  do not call the handler. Removing the node with `v-if` drops its observation
  without a final callback. Remounting starts a new observation. Use
  `onUnmounted` in a component to dispose resources.
- Desktop delivery is asynchronous after presentation. Script updates take
  effect on a subsequent frame. Intermediate writes within a frame can
  produce a single sample. Avoid cyclic writes to the observed geometry.
  Offline commands settle image and layout events before returning and
  report an error if they fail to settle within 64 passes.

The [layout scenario](../crates/ruvue-backend-ruvis/tests/fixtures/layout-events/layout.json)
checks initial delivery, unchanged geometry, resizing, visibility, component
routing and remounting. Run it from its directory with
`ruvue test App.ruvue --scenario layout.json --engine quickjs --scale 1 --json`.
Repeat with `--engine v8` and `--scale 2` to verify logical coordinates.
