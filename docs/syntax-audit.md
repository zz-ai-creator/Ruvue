# Vue 3 and CSS syntax audit

[简体中文](syntax-audit.zh-CN.md) · [Design](design.md) · [Current language](language.md)

The tables preserve the pre-implementation findings. P0 through P2 are implemented for Ruvis. See the [language guide](language.md) and [CSS Lite](css-scope.md) for current behavior and limits.

## Align existing forms first

| Priority | Before P0 | Recommended change and acceptance |
| --- | --- | --- |
| P0 | `const props = defineProps<…>()` works. Removing spaces around `=` or renaming the binding to `options` fails. `withDefaults` also assumes `props`. | Read identifiers and call arguments from the AST. Test formatting and local aliases in script and template independently. [Script setup](https://vuejs.org/api/sfc-script-setup.html) |
| P0 | Parents project named content with `slot="icon"`. Nested `<template #icon>` fails in block parsing. | Parse nested templates, support `#icon` and `v-slot:icon`, and keep `<slot name="icon"/>` as the outlet. Test fallback, multiple children, parent scope and duplicate outlets. Defer scoped slot parameters. [Slots](https://vuejs.org/guide/components/slots.html) |
| P0 | An optional prop requires a default. A model without a default is required. The default model is named `modelValue` but writes use a shared binding. | Distinguish absent values, defaults and explicit `required: true`. Check named models, event ordering and the `update:modelValue` contract before promising Vue behavior. [Models](https://vuejs.org/guide/components/v-model.html) |
| P0 | `number` maps to float. `defineModel<number>()` accepts `ref<number>(0)` and `ref(0.0)`, but rejects `ref(0)` inferred as int. | Prefer explicit `number` at public boundaries. Keep exact integer constraints where needed. Define safe write-back before widening writable fields. Test fractions, limits and rejection without truncation. |
| P0 | `disabled="false"` means false. Bare `disabled` fails. `:disabled="false"` passes. | Recommend bound booleans now. Specify presence semantics for native boolean attributes and declared Boolean props separately. Diagnose ambiguous string literals before migration. [Props](https://vuejs.org/guide/components/props.html) |
| P0 | `color-scheme: system` follows desktop appearance. `light dark`, `dark light` and `normal` fail. | Adopt ordered scheme lists. Verify both desktop preferences and local overrides before migrating `system`. Treat `normal` separately. [CSS Color Adjustment](https://www.w3.org/TR/css-color-adjust-1/) |

## Extend the supported subset

| Priority | Before P0 | Recommended change and acceptance |
| --- | --- | --- |
| P1 | `:class="{ active: active }"` works. Object shorthand and arrays fail. Dynamic styles accept quoted `'flex-grow'`, reject `flexGrow` and restrict keys to layout. | Normalize Vue object keys, support shorthand and arrays, then test order, removal and dynamic paint. Keep stylesheet keys in CSS notation. [Class and style](https://vuejs.org/guide/essentials/class-and-style.html) |
| P1 | A numeric dynamic width means logical px. Static `width: 12` fails and `width: 0` works. | Recommend explicit units for lengths. Keep unitless properties numeric. Decide migration for existing dynamic numbers before changing them. [CSS Values](https://www.w3.org/TR/css-values-4/) |
| P1 | `@click="go"` works. `go()`, inline expressions, `v-on:`, `v-bind:` and `v-show` fail. | Normalize long directives to existing bindings. Route expressions through the JS worker. Test `v-show` retaining instance state separately from `v-if` removal. [Expressions](https://vuejs.org/guide/essentials/template-syntax.html) · [Events](https://vuejs.org/guide/essentials/event-handling.html) |
| P1 | `accessible-label` supplies the native accessible name. `aria-label` fails. | Evaluate mapping `aria-label` to the same native name. Test computed names and conflicts without assuming support for all ARIA. [ARIA](https://www.w3.org/TR/wai-aria-1.2/) |
| P1 | `ref="editor"` enables direct template access to `editor.length` via `defineExpose`. | Evaluate explicit script references with mount and unmount semantics, including keyed lists. [Template refs](https://vuejs.org/guide/essentials/template-refs.html) |
| P2 | Simple variable fallback works. `flex: 1`, `rem`, `calc()`, named colors and `rgb()` fail. Native containers default to flex. | Add standard values based on control needs. Test shorthand expansion, inherited variables and precedence. Document native defaults. [Flexbox](https://www.w3.org/TR/css-flexbox-1/) · [Variables](https://www.w3.org/TR/css-variables-1/) · [Cascade](https://www.w3.org/TR/css-cascade-5/) |

## Keep native boundaries explicit

Keep `.ruvue`, `Window`, `Text`, `switch` and boolean dialog models as native conventions. Keep `.value` in script. Document automatic availability of `ref`, `computed` and child `onUnmounted` as a Ruvue convention. Vue normally imports these APIs. Keep `ruvue/timers` explicit and test disposal on both JS engines. [Reactivity](https://vuejs.org/api/reactivity-core.html) · [Lifecycle](https://vuejs.org/api/composition-api-lifecycle.html)

## Reproduce

Run `ruvue check App.ruvue --backend ruvis --json` on one variant at a time. For the numeric case, import a child with `const count = defineModel<number>()` and bind it with `<Counter v-model="n"/>`. Change only the parent initializer. For CSS, attach the rule to a rendered div. Verify accepted changes with `tree`, `render` and scenario tests on QuickJS and V8. Update CLI capabilities, examples and diagnostics in the same change.

Implementation references include [setup parsing](../crates/ruvue-compiler/src/setup.rs), [component macros](../crates/ruvue-compiler/src/setup/macros.rs), [instance resolution](../crates/ruvue-backend-ruvis/src/emit/components.rs), [native bindings](../crates/ruvue-backend-ruvis/src/emit/live.rs) and [CSS lowering](../crates/ruvue-backend-ruvis/src/style.rs).
