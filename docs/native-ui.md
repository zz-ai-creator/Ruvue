# Native UI contracts

> Frozen Slint reference. See [Ruvue language and components](language.md)

> This milestone describes an earlier release. See [M7](m7.md) for current script execution, callbacks and engine selection.

English · [Chinese (Simplified)](native-ui.zh-CN.md)

[Recorder](../examples/recorder/Recorder.ruvue) exercises the session timer, animation, menu and popup. [Confirm](../examples/recorder/Confirm.ruvue) is a standalone dialog. These examples exercise UI behavior only. The session counter counts timer callbacks. Audio capture and precision elapsed-time measurement belong to the host.

## Creation and notifications

```vue
<script setup>
const running = model(false)
const ticks = output(-1)
const changes = output(0)
function reset() { ticks.value = 0 }
function count() { ticks.value++ }
function notify() { changes.value++ }
function toggle() { running.value = !running.value }
</script>
<template>
  <Window @init="reset" @changed-running="notify">
    <Timer interval="1s" :running="running" @triggered="count"/>
    <Button @click="toggle">{{ ticks }}</Button>
  </Window>
</template>
```

The root accepts @init and @changed-NAME for a declared property. Initialization runs on component creation. It shares one init block with the initial palette selection. Slint schedules change callbacks, so identical writes and a change followed by a reset in one batch can produce no notification. A native widget's @changed keeps its own callback signature.

Timer is a nonvisual Slint element. Bind running or use an unconditional template ref and an event such as `@click="clock.restart()"`. Direct actions include start, stop and restart. Choose one owner for running. Explicit writes can replace a binding. Destroying the component releases its timer. Hiding a window can leave its component alive.

## Appearance

```css
.badge {
    background: linear-gradient(90deg, #103457 0%, #217b81 100%);
    box-shadow: 0px 3px 6px #10203044;
    transform-origin: 100px 24px;
    transform: rotate(0deg) scale(1);
    opacity: 0.6;
    transition: opacity 180ms ease-in-out, transform-scale 200ms ease;
}
.active { opacity: 1; transform: rotate(1deg) scale(1.02); }
```

Combine `class="badge"` with `:class="{ active: running }"`. Class changes update property bindings. Each transition generates a Slint animate block on the base element. Entry and exit share a duration and easing, including interrupted changes. For asymmetric transitions and named Slint states, register a native component with [--lib](component-registry.md).

Linear gradients take degrees. Radial gradients use circle. Supply at least two colors with optional nondecreasing percentage stops. A shadow uses two offsets, nonnegative blur and a color. Origin coordinates use px. Rotation and uniform scaling use Slint's fixed transform order. Position elements with x and y outside managed layouts. Transition targets include opacity, size, position, color, background, border-radius, transform-rotation and transform-scale where supported by the element. Use ms or s and linear, ease, ease-in, ease-out or ease-in-out.

## Components and resources

- Register exported .slint components via --lib. Native source stays in its own file and retains the Slint type checker. Inline raw template blocks remain outside this contract.
- `v-tr-text="Save"` emits a literal @tr call for a writable string property. `v-tr-title="Recorder | Details"` adds a context. `v-tr-text="Recorder | {n} second | {n} seconds | ticks"` adds a plural and an int binding. The vertical bar separates fields. The application supplies catalogs and locale selection.
- Flickable uses content-height and content-width. ScrollView remains available through the standard registry. Keep the viewport dimensions separate from content dimensions.
- Dialog can be the application root. StandardButton uses native kind values and @clicked. The host owns modality and closing.
- Give PopupWindow an unconditional ref. Bind a button to `@click="info.show()"` or `@click="info.close()"`. Slint owns positioning, close policy and focus.
- ContextMenuArea contains a Menu and the interactive content. MenuItem uses title, enabled and @activated. Nest Menu for submenus.

## Synchronous actions

```ts
function next(n: int): int { return Math.max(n + 1, 0) }
function tick() {
    const value = next(ticks.value)
    if (running.value) { ticks.value = value } else { ticks.value = 0 }
}
```

Use immutable scalar locals and braced conditions. Keep else on the same line as the closing brace. Typed functions are private, require a final return and can call earlier typed functions. A native callback with a scalar result requires the exact signature. The result is returned synchronously. Component event declarations still signal void events.

Pure bindings support Slint Math.abs, Math.min, Math.max, Math.round, Math.ceil and Math.floor. Min and max take two compatible numeric arguments. The rounding operations produce integers. Slint precision and rounding rules apply. Arbitrary calls, recursion, exceptions and asynchronous execution remain outside the static grammar.

See [compiler tests](../crates/ruvue-backend-slint/tests/p2.rs), [native tests](../crates/ruvue-backend-slint/tests/native-p1/probe.rs) and [verification](workspace.md).
