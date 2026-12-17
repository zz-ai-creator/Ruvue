# Slint · Ruvue language specification draft

> The [M7 execution model](m7.md) compiles UI to Slint and runs all user scripts on a worker. QuickJS is the default for scripts. Select V8 with `--engine v8` or `runtime.engine`. Script-free applications use a native host.

English · [Chinese (Simplified)](language-slint.zh-CN.md)

This document distinguishes implemented syntax from proposed extensions. The `ruvue-parser` crate extracts outer blocks. The workspace compiler implements the subset described in [M1](m1.md), [local components](modules.md) and [native reactivity](reactivity.md).

## File structure

A UTF-8 .ruvue file (also accepted with the .vue extension) contains one template, optionally one script and one style block. Use lowercase paired outer tags in any order, separated only by whitespace. Each block ends at its first literal closing tag. Template markup follows a case-sensitive XML subset with quoted attributes, entities and a single root.

```vue
<script setup lang="ts">
const title = input('Counter')
const count = model<int>(0)
const doubled = computed(() => count.value * 2)
const changed = event<int>()
function increment() {
  count.value++
  changed(count.value)
}
</script>
<template>
  <div class="counter">
    <Text>{{ title }}</Text>
    <Text>{{ doubled }}</Text>
    <Button @click="increment">Increment</Button>
  </div>
</template>
<style scoped>
.counter { display: flex; flex-direction: column; gap: 8px; padding: 16px; }
</style>
```

Import this component into a Window. The initial doubled value is zero. One click shows two and sends one change with value one. A parent write of three updates the display to six without calling increment.

## Properties, permissions and references

`const` protects the reference. The declaration controls writes through .value. Input and computed references are read-only inside a component. Output can be updated internally and read externally. Model supports two-way links. Private ref state is local.

```ts
const count = model<int>(0)
const progress = model<float>(0)
const loading = ref(false)
const ready = output(false)
const doubled = computed(() => count.value * 2)
function update() {
  count.value++
  loading.value = true
  ready.value = !loading.value
}
```

Writing to doubled, assigning to count directly and incrementing count without .value are errors. TypeScript readonly alone cannot describe the direction of a property. JS-style and TS-style setup share the same permission checks.

The [type rules](reactivity.md#types-and-dependencies) distinguish integer, decimal and exponent literals. Explicit scalar generics are available. Length and color generics, unit literal syntax and type imports remain proposals. Use static native attributes or CSS Lite where supported.

## Templates and events

| Syntax | Behavior |
| --- | --- |
| `{{ count }}` | Interpolate a single unwrapped scalar |
| `:enabled="ready"` | One-way value binding |
| `v-model:count="hours"` | Link two writable properties of identical type |
| `ref="child"` | Name a stable instance to read public outputs |
| `@click="increment"` | Resolve a native callback or documented alias |
| `@changed="onChanged"` | Validate a handler against the declared event |
| `v-if="ready"` | Create a conditional native element |
| `v-for="item in items"` | Repeat a string or fixed-record model with an optional index |

Bare references in templates are automatically unwrapped only in value positions. Event listeners retain handler identity. Nested objects and arbitrary script expressions are outside this subset. See [event declarations](reactivity.md#events) for scalar and tuple payloads.

## CSS Lite

Scoped single-class rules apply at compile time. Later declarations take precedence. Dynamic values retain native dependencies. The example above selects VerticalLayout with 16px padding and 8px spacing. The [CSS reference](css-lite.md) covers grid placement, flex wrapping, geometry, colors and text. [Dynamic styles](reactivity.md#dynamic-styles) cover conditional classes and inline values.

Use standard widgets by default. Third-party libraries are explicit opt-ins. Do not bypass component permissions, theme contracts or state handling.

## Diagnostics and extensions

Diagnostics identify the source file, line, column and reason. Unsupported properties such as backdrop-filter must fail instead of disappearing. The [line map](m1.md#diagnostics-and-source-maps) traces Slint semantic diagnostics to the source. Native backend failures may retain generated locations. The root parser reports UTF-8 byte offsets.

Current native library access uses [registered Slint exports](component-registry.md). A raw Slint template block, named slots, general watch, asynchronous scheduling and lifecycle integration remain design topics. See the [execution boundary](design.md#static-compilation-boundary) before proposing syntax.
