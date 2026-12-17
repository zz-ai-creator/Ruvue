# Local components and slots

> Frozen Slint reference. See [Ruvue language and components](language.md)

English · [Chinese (Simplified)](modules.zh-CN.md)

[Settings](../examples/settings/Settings.ruvue) composes four reusable components. Use `cargo run --locked --bin ruvue -- run examples/settings/Settings.ruvue` to launch it. Replace `run` after the separator with `emit` and append `--target slint` to inspect the output.

```vue
<script setup>
import Section from './components/Section.ruvue'
import OptionRow from './components/OptionRow.ruvue'
</script>
<template>
  <Window>
    <Section heading="Editor">
      <OptionRow caption="Autosave" note="Save on focus loss" enabled="true" />
    </Section>
  </Window>
</template>
```

[OptionRow](../examples/settings/components/OptionRow.ruvue) imports Description relative to its own file. This simplified variant shows one-way input.

```vue
<script setup>
import Description from './Description.ruvue'
defineProps({ caption: String, note: String, enabled: Boolean })
</script>
<template>
  <HorizontalLayout>
    <Description :title="caption" :detail="note" />
    <Switch :checked="enabled" />
  </HorizontalLayout>
</template>
```

## Contracts

- The entry file uses Window. A child component has a single non-window root. Scoped styles belong to the declaring file. Slotted content keeps the caller's styles.
- Default imports must start with `./` or `../` and end in .ruvue or .vue. Local aliases start with an uppercase ASCII letter and contain letters or digits. Avoid registered names. Imports resolve to canonical paths and share one generated definition. The compiler rejects cycles and chains deeper than 64.
- Declare required props once with `defineProps`. String, Boolean and Number map to string, bool and float. A typed declaration can use `const props = defineProps<{ title: string; copies: int }>()`. Use `{{ props.title }}` for a complete text interpolation and `:title="title"` for forwarding. Static booleans use quoted true or false. The template reserves class and ref.
- One empty `<slot />` maps to Slint `@children`. A component without a slot rejects nested content. Wrap free text in Text.
- The [reactive version](reactivity.md) uses model for two-way updates and explicit component events. Named slots, arbitrary expressions and general script execution remain outside this contract.
