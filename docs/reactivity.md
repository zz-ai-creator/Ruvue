# Native reactivity and events

> Frozen Slint reference. See [Ruvue language and components](language.md)

> This milestone describes an earlier release. See [M7](m7.md) for current script execution, callbacks and engine selection.

English · [Chinese (Simplified)](reactivity.zh-CN.md)

[Settings](../examples/settings/Settings.ruvue) compiles to Slint properties, bindings and callbacks. Run `cargo run --locked --bin ruvue -- run examples/settings/Settings.ruvue`. For generated Slint replace the last run with emit and append `--target slint`.

## State and permissions

| Declaration | Slint | Inside the component | Parent |
| --- | --- | --- | --- |
| ref | private property | Read and write | Hidden |
| computed | private binding | Read only | Hidden |
| input | in property | Read only | Supply a value |
| output | out property | Read and write | Read only |
| model | in-out property | Read and write | Read, set or link |

```vue
<script setup>
const count = ref(0)
const doubled = computed(() => count.value * 2)
function increment() { count.value++ }
</script>
<template>
  <Window>
    <VerticalLayout>
      <Text>{{ doubled }}</Text>
      <Button @click="increment">Increment</Button>
    </VerticalLayout>
  </Window>
</template>
```

Write one const declaration per line. Use .value explicitly in script. A complete interpolation or :property binding unwraps a top-level reference. Handler bodies support assignments, standalone numeric increments and declared event calls. General script execution, watch, asynchronous work and persistence are outside this stage.

## Types and dependencies

```ts
const doubled = computed(() => (count.value + 1) * 2)
const count = ref(16777217)
const active = computed(() => count.value > 0 && doubled.value >= 10)
const progress = model(0.0)
const ratio = ref<float>(0)
```

Integer literals infer signed 32-bit int. Decimal and exponent notation infer float. Use ref, input, output or model with explicit int, float, string or boolean types. Existing code that initializes fractional state with zero should use 0.0 or an explicit float. A literal integer can initialize a float when exactly representable. References keep their declared type. Native number maps to float and does not promise JS double precision.

The compiler checks integer literal range, overflow of pure integer constant arithmetic, nonfinite floats, underflow to zero and lossy integer-to-float literals. Runtime arithmetic follows Slint. The integer 16777217 stays exact, while dividing it by two produces the rounded float 8388608. No runtime overflow instrumentation is added.

Parentheses control grouping. Integer addition, subtraction and multiplication yield int. Division yields float. String addition concatenates strings. Numeric comparisons use <, <=, > and >=. Strict equality and inequality use === and !== on matching scalars. Logical operators require booleans and preserve short-circuit behavior. Conditional branches must agree in type.

Declarations are collected before resolving computed dependencies and checking handlers. Acyclic forward references work. Both branches are checked for unknown names and dependency cycles even when evaluation is lazy. Errors show the cycle path. Pure expressions allow selected Slint Math functions and reject other calls, mutation and increments. The parser accepts simple strings without escapes and single-line expressions.

## Binding across components

`<Profile v-model:username="username" />` links parent state to an in-out model. Inside Profile, `<LineEdit v-model="username" />` links the editor to that same model. Both links use Slint `<=>`. One-way input does not write back. Custom default models use modelValue. Named models support multiple links.

LineEdit and TextInput default to text, Switch and CheckBox to checked, Slider and SpinBox to value. Other controls use named links checked against their public in-out interface. Both sides must be writable scalars of the same type.

[Bindings](../examples/bindings/Bindings.ruvue) uses `<Snapshot ref="snapshot" :title="title" />` and `{{ snapshot.result }}`. An instance ref can read a public output or model from an interpolation, one-way binding or condition. Inputs, callbacks and private state remain inaccessible. The instance name must be unique in the template and can be referenced before its declaration. Roots and conditional or repeated subtrees cannot be named this way.

## Conditions and lists

```vue
<script setup>
const notify = ref(true)
const channels = ref(['Success', 'Failure', 'Canceled'])
</script>
<template>
  <Window>
    <VerticalLayout>
      <Switch v-model="notify" />
      <HorizontalLayout v-if="notify">
        <Text v-for="channel in channels">{{ channel }}</Text>
      </HorizontalLayout>
      <Text v-if="!notify">Build alerts paused</Text>
    </VerticalLayout>
  </Window>
</template>
```

v-if accepts a boolean reference or its negation. Keep persistent state outside conditionally created elements. v-for supports string arrays, fixed records and `(item, index) in items` with a zero-based index. Loop variables are scoped to their element and descendants. Replace the whole model with `items.value = []`. Key-based reuse, array methods and editable fields remain pending. Use separate elements for the two directives and keep both off roots and slots.

## Events

The registry supplies public callback signatures. Use `@changed` on Slider, `@edited` on SpinBox, or `@accepted` on LineEdit. Button and TouchArea map click to clicked. Hyphens and underscores normalize together for native names. Duplicate listeners are errors.

[Draft](../examples/events/Draft.ruvue) forwards LineEdit.accepted with `@accepted="confirmed"`. The component also emits a typed pair.

```ts
const confirmed = event<string>()
const submitted = event<[string, int]>()
function submit() {
  submitted(title.value, copies.value)
}
```

The [parent](../examples/events/Events.ruvue) listens with `@submitted="save"` and declares `function save(label: string, quantity: int)`. Use event() for zero arguments. Supported scalar arguments include string, boolean, int, float and number. Match order, arity and types. A native handler with no arguments can ignore scalar payloads. Forwarding requires an exact signature. Native scalar results require [typed handlers](native-ui.md). Structured arguments remain unsupported.

## Dynamic styles

```vue
<Text class="status" :class="dirty ? 'changed' : 'normal'">{{ status }}</Text>
<Text :style="{ color: dirty ? 'var(--palette-accent-background)' : 'var(--palette-foreground)' }">{{ last }}</Text>
```

Static classes provide defaults. Conditional classes override them in object order. Inline bindings win regardless of attribute order. A missing branch needs a base value.

## Interaction checklist

1. Launch Settings. Reset starts disabled. Change Format on save and verify that the status and button update.
2. Reset and edit the name. Toggle all three switches. Reset again. Expect Alex and the original on, off, on sequence.
3. Disable Build alerts. The list disappears and the latest switch name changes. Reset restores the list and clears the message. These controls only affect the demo.
4. In Bindings, edit either text field, adjust both numbers, capture the name and reset. The child snapshot should survive.
5. In Events, pressing Enter in the name editor confirms the text without submitting. Change the copy count and click Submit. The parent receives both fields once. Focus Submit and press Space to verify one additional submission.

## Fixed records and dynamic properties

In [People](../examples/people/People.ruvue) the first row defines the field names and scalar types. Field order may vary. Templates read fields within loop scope. Use ref for private models and model for host access. Handlers can replace or clear the array. A Rust VecModel can notify individual row changes. Field write-back requires stable row identity and remains disabled.

```vue
<script setup>
const users = model([{ name: 'Ada', online: true }])
const size = ref(160)
function clear() { users.value = [] }
</script>
<template>
  <Window>
    <VerticalLayout>
      <Text v-for="user in users" class="base" :class="{ active: user.online }"
            :style="{ width: size + 'px', opacity: user.online ? 1 : 0.5 }">{{ user.name }}</Text>
      <Button @click="clear">Clear</Button>
    </VerticalLayout>
  </Window>
</template>
<style scoped>
.base { color: var(--palette-foreground); }
.active { color: #137b76; }
</style>
```
