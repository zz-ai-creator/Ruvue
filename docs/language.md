# Ruvue language and components

English · [简体中文](language.zh-CN.md)

Use a relative default import for each .ruvue or .vue component. Templates and CSS Lite compile ahead of time. QuickJS or V8 runs the script. This example defines an editor for a parent to import.

```vue
<script setup lang="ts">
const props = withDefaults(defineProps<{ label: string; locked?: boolean }>(), { locked: false })
const value = defineModel<string>({ required: true })
const length = computed<int>(() => value.value.length)
defineExpose({ length })
const emit = defineEmits<{ clear: [previous: string] }>()
function clear() {
  const previous = value.value
  value.value = ""
  emit("clear", previous)
}
</script>
<template>
  <div class="field">
    <input v-model="value" :disabled="locked" :accessible-label="label"/>
    <div @click="clear" :disabled="locked"><slot><Text>Clear</Text></slot></div>
  </div>
</template>
<style scoped>
.field { display: flex; gap: 8px; }
</style>
```

## Component contracts

- Declare read-only props with `defineProps`. Read `props.label` in script and `label` in the template. Optional props may omit defaults.
- Use `ref` for private state and `computed<T>` for read-only derived values. Use `.value` in script. Component fields currently support string, boolean, number, int and float.
- Bind `defineModel<T>()` with `v-model`. Pair `const count = defineModel<int>('count', { default: 0 })` with `v-model:count` for a named model. Supply a compatible writable field.
- Declare event payload tuples with `defineEmits`. Listen with `@clear="onClear"`. A parent can read explicitly exposed values with `ref="editor"` and `{{ editor.length }}`. Exposed values cannot be model targets.
- Use `<slot/>` and `<slot name="icon"/>` with optional fallback content. Project children with `<template #icon>`. Projected expressions and scoped classes belong to the caller. Theme tokens, fonts, language metadata and direction inherit through the view tree with local overrides.
- Use one keyed `v-for` level. Reordering preserves instances. Removing a key or a `v-if` branch runs `onUnmounted`.

## Template bindings and component references

Use `v-bind:prop` or `:prop`, and `v-on:click` or `@click`. Use field names in the template and `.value` in script. Interpolations, conditions, dynamic labels and styles accept single JS expressions. The compiler parses expressions and emits worker-side derivations and event handlers. Events can call functions, assign values and increment refs. Bindings reject assignment and increment. Use `$event` for the first component event argument. Native clicks provide no DOM event object. Keep closures, multiple statements and complex row calculations in script. Row templates can bind `row.field` directly.

```vue
<script setup>
import CountButton from './parts/CountButton.ruvue'
const visible = ref(true)
const counter = useTemplateRef('counter')
const report = computed<string>(() => 'Count ' + (counter.value?.count ?? 0))
</script>
<template>
  <Window>
    <div v-on:click="visible = !visible" aria-label="Toggle"><Text>Toggle</Text></div>
    <CountButton ref="counter" v-show="visible" label="Local"/>
    <Text>{{ report }}</Text>
  </Window>
</template>
```

- `v-show` hides a view while retaining the instance, state and timers. `v-if` unmounts the instance. Window and dialog roots do not accept `v-show`.
- The value of `useTemplateRef('counter')` is null before mount and after unmount. It provides read-only access to fields declared by `defineExpose`. One keyed list level provides a read-only array in current row order. Removed instances no longer expose values. These references provide no native handles or DOM.
- `aria-label` and `accessible-label` map to the same native accessible name. Choose one. Dynamic names must be nonempty. Only the name is mapped.
- [Bindings example](../crates/ruvue-backend-ruvis/examples/Bindings.ruvue) · [Scenario](../crates/ruvue-backend-ruvis/examples/bindings.json) · [Dynamic styles](css-scope.md)

## Prop and model boundaries

- Use local aliases for `defineProps` and `withDefaults`. Absent optional props yield `undefined` in script except booleans, which default to false. Explicit scalar defaults take precedence. Native scalar transport uses an empty string, zero or false for absent values. Compute a display value in script when absence matters.
- Use bare `disabled`, `:disabled="false"` or a field binding. The static string `disabled="false"` produces a diagnostic. Component Boolean props follow the same rule.
- Models are optional by default and use local state when unbound. Specify `{ required: true }` to require a binding. A child write updates the shared value before notifying `@update:modelValue` or a named listener such as `@update:count`. Native edits notify on commit. Parent assignments do not emit child updates.
- `number` maps to float. A `defineModel<number>()` can bind to `ref(0)`. Writes to that integer accept only signed 32-bit integers and throw TypeError before mutation on failure. Use `ref<number>(0)` for fractional values.
- `<template #icon>` and `<template v-slot:icon>` accept multiple children. Slot parameters remain unsupported. Legacy `slot="icon"` still parses.
- [Runnable example](../crates/ruvue-backend-ruvis/examples/Contracts.ruvue) · [Child](../crates/ruvue-backend-ruvis/examples/parts/Stepper.ruvue)

## Native views

Use `Window` and `Text` for windows and text. Use `div` with CSS flex or grid for layout. An `input` needs a writable string model and accessible label. Bind a boolean to `<switch v-model="active">`. Bind a writable boolean to `<dialog v-model="open" width="320px" height="180px">`. Set `open.value` in script. Only one modal dialog may be open at a time.

The host currently generates style combinations for up to four distinct native switch models per window. Private component booleans do not use those slots.

Import `setInterval`, `clearInterval`, `setTimeout` and `clearTimeout` by name from `ruvue/timers`. Supply a callback and a positive integer delay in milliseconds up to 2147483647. Cancel by ID within the owning instance. Unmount cancels outstanding tasks. Use `advanceMs` in scenarios.

[Components](../crates/ruvue-backend-ruvis/examples/Components.ruvue) · [Instances](../crates/ruvue-backend-ruvis/examples/Instances.ruvue) · [Settings](../crates/ruvue-backend-ruvis/examples/Settings.ruvue) · [Recorder](../crates/ruvue-backend-ruvis/examples/Recorder.ruvue)

[Slint · frozen reference](language-slint.md)
