# Ruvue language and components

Use `.rv` for new components. Existing `.vue` and `.ruvue` files remain supported. See [Native Rust views, components and live updates](native-views.md) or run `ruvue run examples/rust-tasks/App.rv --watch`.

English · [简体中文](language.zh-CN.md) · [Element semantics](reference/elements.md)

[Event interfaces](reference/events.md) · [Rust views](native-views.md) · [Host API](guide/script-host.md)

## Component syntax

Start with the same counter in both languages. Both files use [the same scenario](../examples/languages/test.json). See [paired Rust and TS syntax](reference/syntax.md) for models, props and events.

### Rust

```vue
<template>
  <window title="Counter" width="320px" height="180px">
    <button @click="add()">Count {{ count }}</button>
  </window>
</template>
<script lang="rust">
#[derive(Default)]
struct State {
    count: i32,
}

impl State {
    fn add(&mut self) {
        self.count += 1;
    }
}
</script>
```

### TypeScript

```vue
<template>
  <window title="Counter" width="320px" height="180px">
    <button @click="add">Count {{ count }}</button>
  </window>
</template>
<script setup lang="ts">
const count = ref(0)
function add(): void {
    count.value++
}
</script>
```

## TypeScript component interface in detail

Import .rv or .vue components using the [shared resolver for libraries, components, scripts and styles](stylesheets.md#resource-resolution). Templates and CSS Lite compile ahead of time. QuickJS or V8 runs TS/JS scripts. This example defines an editor for a parent to import.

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
    <div @click="clear" :disabled="locked"><slot><text>Clear</text></slot></div>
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
- JS/TS templates support one keyed `v-for` level. [Native Rust views](native-views.md) also support nested iteration. Reordering preserves instances. Removing a key or a `v-if` branch runs `onUnmounted`.

### Component events with native names

When the child declares `select` and `click`, these listeners receive the child's emitted arguments. A native click on a button inside the child does not call them again.

```vue
<Emitter @select="both" @select.once="first($event)" v-on:click="first($event)" />
```

When the child emits `select(42, true)`, `both` gets both arguments and `first` gets only 42. A second emission calls only `both`. Each instance tracks its own one-time listeners. Remounting after `v-if` registers them again. Rust method references must match the entire tuple. Write `reset()` to discard all arguments. In JS, `defineEmits(['select'])` declares only a name. In TS, `defineEmits<{ select: [] }>()` requires zero arguments.

Compare the [Rust](../tools/events/ComponentOnce.rv), [TS](../tools/events/ComponentOnceTS.rv) and [JS](../tools/events/ComponentOnceJS.rv) examples.

## Template bindings and component references

Use `v-bind:prop` or `:prop`, and `v-on:click` or `@click`. Use field names in the template and `.value` in script. Interpolations, conditions, dynamic labels and styles accept single JS expressions. The compiler parses expressions and emits worker-side derivations and event handlers. Events can call functions, assign values and increment refs. Bindings reject assignment and increment. Use `$event` for the first component event argument. Native clicks provide no DOM event object. Keep closures, multiple statements and complex row calculations in script. Row templates can bind `row.field` directly.

```vue
<script setup>
import CountButton from './parts/CountButton.rv'
const visible = ref(true)
const counter = useTemplateRef('counter')
const report = computed<string>(() => 'Count ' + (counter.value?.count ?? 0))
</script>
<template>
  <window>
    <div v-on:click="visible = !visible" aria-label="Toggle"><text>Toggle</text></div>
    <CountButton ref="counter" v-show="visible" label="Local"/>
    <text>{{ report }}</text>
  </window>
</template>
```

- `v-show` hides a view while retaining the instance, state and timers. `v-if` unmounts the instance. `window` and dialog roots do not accept `v-show`.
- During setup, call `provide('group', { model, select })` and read it from a descendant with `const group = inject('group', fallback)`. A string or symbol selects the nearest rendered ancestor, including a slot host. Slot expressions retain their lexical owner. Values preserve identity in the script worker. Read refs via `.value`. A provided `undefined` shadows the fallback. Use `inject(key, factory, true)` for a lazy default. Keyed instances retain their context on reorder. Dispose registrations in `onUnmounted`. See the [context example](../crates/ruvue-backend-ruvis/tests/fixtures/context/App.rv).
- The value of `useTemplateRef('counter')` is null before mount and after unmount. It provides read-only access to fields declared by `defineExpose`. One keyed list level provides a read-only array in current row order. Removed instances no longer expose values. These references provide no native handles or DOM.
- `aria-label` and `accessible-label` map to the same native accessible name. Choose one. Dynamic names must be nonempty. Only the name is mapped.
- [Bindings example](../crates/ruvue-backend-ruvis/examples/Bindings.rv) · [Scenario](../crates/ruvue-backend-ruvis/examples/bindings.json) · [Dynamic styles](css-scope.md)

## Prop and model boundaries

- Use local aliases for `defineProps` and `withDefaults`. Absent optional props yield `undefined` in script except booleans, which default to false. An optional Boolean can opt out with `withDefaults(defineProps<{ disabled?: boolean }>(), { disabled: undefined })`. In script, `props.disabled ?? inherited` then preserves an explicit false. Explicit scalar defaults take precedence. Native scalar transport uses an empty string, zero or false for absent values. Compute a display value in script when absence matters.
- Use bare `disabled`, `:disabled="false"` or a field binding. The static string `disabled="false"` produces a diagnostic. Component Boolean props follow the same rule.
- Models are optional by default and use local state when unbound. Specify `{ required: true }` to require a supplied value. With `v-model`, a child write updates the shared value before notifying `@update:modelValue` or a named listener such as `@update:count`. Native edits notify on commit. Parent assignments do not emit child updates.
- `number` maps to float. A `defineModel<number>()` can bind to `ref(0)`. Writes to that integer accept only signed 32-bit integers and throw TypeError before mutation on failure. Use `ref<number>(0)` for fractional values.
- `<template #icon>` and `<template v-slot:icon>` accept multiple children. Slot parameters remain unsupported. Legacy `slot="icon"` still parses.
- In an imported component, use `v-if="$slots.before"` on a wrapper or `:class="{ leading: !!$slots.before, empty: !$slots.default }"`. Each call site resolves these tests before projection. A supplied template counts even when empty. Fallback content alone leaves the slot absent. Use a declared outlet name. In `v-if` and object-style `:class` bindings, chain slot tests with either `||` or `&&` and at most one live boolean or truthiness check, as in `v-if="!!label || !!$slots.default || !$slots.icon"`. Mixed operators, slot calls and dynamic names are unsupported. A blank bound `aria-label` on a button falls back to its content, including nested projected text and excluding `aria-hidden` descendants. An unnamed button still raises an error.
- [Runnable example](../crates/ruvue-backend-ruvis/examples/Contracts.rv) · [Child](../crates/ruvue-backend-ruvis/examples/parts/Stepper.rv)

### Controlled and local state

Use one of these forms for a child declaring `const keys = defineModel<string[]>("checkedItems", { default: [] })`.

| Binding | Effect of assigning a new array to `keys.value` |
|---|---|
| `<Pick/>` | The instance owns its selection. |
| `<Pick :checkedItems="initial"/>` | The child starts with the supplied array and keeps local replacements until the parent supplies a different array. |
| `<Pick :checkedItems="selection" @update:checkedItems="decide"/>` | The child proposes a selection. The parent handler can assign it, transform it or leave the current selection unchanged. A read-only computed source is valid here. |
| `<Pick v-model:checkedItems="selection"/>` | The child writes through to a writable parent field. |

Use `:modelValue` and `@update:modelValue` for the default model. Supply each model once. Replace arrays instead of mutating their shared contents in place. See the [controlled model example](../crates/ruvue-backend-ruvis/tests/fixtures/controlled/App.rv).

Inside a component, `defineModel()` exposes a read-only `isBound` flag. It is true when the parent supplies a model binding or its value prop, including a seed without an update listener. It does not indicate whether the parent accepts updates.

An inline getter such as `computed<string[]>((previous = []) => [...previous, String(props.step)])` receives its last successful result. The first evaluation receives `undefined`. Each mounted instance keeps its own result. Repeated reads with unchanged dependencies reuse it. Treat previous values as immutable, replace arrays on update, and keep the getter free of side effects. Only evaluated results are retained. See the [history fixture](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Previous.rv).

### Root attributes and listeners

Declared props and model names take precedence. Other supported native attributes pass to the single rendered root, including `id`, `for`, `role`, `tabindex`, accessibility attributes, `disabled`, `required`, `readonly`, `placeholder`, `lang` and `dir`. An outer scalar attribute overrides a matching root attribute. Classes accumulate. Use distinct keys across dynamic style bindings. Native validation still applies to the resulting element. Arbitrary attributes and an `$attrs` object are unsupported.

Declared events consume their listeners once. Otherwise a native click or filtered key listener runs after the root's matching listener, from inner to outer. Matching key listeners retain `.prevent` if either uses it. This affects native default handling and ancestor routing. Both handlers on the same root still run.

Use `const id = useId()` in setup to allocate a string once per mounted instance. Use the string directly in script and templates, for example `:id="id + '-hint'"`. Each call allocates a fresh ID within the script worker. Keyed reordering preserves IDs. A remount allocates new ones. Keep explicit IDs distinct from generated IDs.

## Native views

Use `window` and `text` for windows and text. Use `div` with CSS flex or grid for layout. Give each input an accessible name. Text inputs bind to strings. For a switch with a DOM change listener, use `<input type="checkbox" role="switch" aria-label="Alerts" v-model="active" @change="changed"/>`. The listener receives an Event. Read `event.target.checked` after narrowing the target to a checkbox. A controlled component can emit the requested boolean separately. Updating the model in code does not fire change. Bind a writable boolean to `<dialog v-model="open" width="320px" height="180px">`. Set `open.value` in script. Only one modal dialog may be open at a time.

For a modeless list, place `<dialog popover="auto" v-model="opened" width="100%" height="48px" @close="commit">` immediately after a focusable trigger in the same container. The overlay follows the trigger width without affecting layout. Use a writable boolean initially set to false. Native dismissal writes false before calling the optional zero-argument close handler. A script write does not emit close. Only one overlay can be active.

Declare flat record inputs with `defineProps<{ options: { value: string; label: string; ariaLabel?: string }[] }>()`. Use a stable, unique field as the key in `v-for="item in options" :key="item.value"`. Fields must be scalars. A computed array can supply derived columns such as `name: item.ariaLabel || item.label`. Replace the array when options change. An anchored dialog accepts `:height="height"` with a finite positive number of logical pixels while open. See the [keyed picker](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/RecordPicker.rv).

Single-line inputs accept `placeholder`, `readonly` and `aria-invalid` as literals or bindings. A hint is separate from the value and clipboard. Read-only fields allow focus, selection and copying. Tab and Shift+Tab select the existing text on entry. A pointer click positions the caret.

Use `required` or `:required="mandatory"` on an input. The roles `combobox`, `checkbox`, `radio`, `radiogroup` and native inputs support boolean `aria-required` and `aria-invalid`. A true native or ARIA requirement marks the field as required. Application code decides when a field is invalid.

A label targeting a radio group by ID does not activate or name it. Use `aria-labelledby` on the group to reference the label and `aria-describedby` for hints.

Give each mounted target a unique `id`. A `<label for="email">` delegates pointer activation to its control. When computing the editor name, `aria-labelledby` takes priority over `aria-label` and then associated labels. Use `aria-describedby="warning hint"` to expose separate help text. Both reference attributes accept space-separated IDs in reading order. Text updates and conditional mounting refresh the resolved name and description. See the [field example](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/FieldRefs.rv).

A label may stand alone. An empty dynamic `:for` removes an existing association. A blank dynamic `:aria-label` on a label falls back to its visible text. Use `aria-hidden="true"` on decorative subtrees to exclude their text from the enclosing accessible name while keeping it visible. The CLI exposes inherited visibility as `accessibilityHidden`. Avoid hiding focusable content.

A noninteractive `<div role="alert">` exposes its visible text as an assertive alert. Its `id` can be referenced by `aria-describedby`. Use conditional branches to switch between an alert and ordinary text. The role is static.

Use `<div role="img" aria-label="More">` for a named graphic such as an inline SVG. Keep controls outside the graphic. Bind `:aria-label="title"` and `:aria-hidden="decorative"` together when a graphic can become decorative. A hidden image drops its accessible name and stays out of the Tab order.

Use [a single filled SVG path](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Vector.rv) for a decorative vector. Set a numeric `viewBox`, static `path d`, `fill="currentColor"`, and explicit CSS width and height. The path inherits CSS color, including dynamic inline color changes. Clearing an inline override restores the cascaded color. Give the enclosing control an accessible name. Scripts, external resources and arbitrary SVG markup are outside this subset.

The host currently generates style combinations for up to four distinct native switch models per window. Private component booleans do not use those slots.

Import `setInterval`, `clearInterval`, `setTimeout` and `clearTimeout` by name from `ruvue/timers`. Supply a callback and a positive integer delay in milliseconds up to 2147483647. Cancel by ID within the owning instance. Unmount cancels outstanding tasks. Use `advanceMs` in scenarios.

[Components](../crates/ruvue-backend-ruvis/examples/Components.rv) · [Instances](../crates/ruvue-backend-ruvis/examples/Instances.rv) · [Settings](../crates/ruvue-backend-ruvis/examples/Settings.rv) · [Recorder](../crates/ruvue-backend-ruvis/examples/Recorder.rv)



### Viewport dialogs

Use `<dialog v-model="opened" width="100%" height="100%">` for a full-window modal layer. Center a panel with flex layout inside that layer. Give the panel `role="dialog" aria-modal="true" aria-labelledby="title"` and a heading such as `<h2 id="title">Settings</h2>`. The role describes the panel. The surrounding layer controls keyboard navigation.

Opening moves focus to the first enabled descendant. Tab and Shift+Tab cycle inside the top layer. Escape closes one layer and restores its previous focus. A separate pointer-only backdrop can use `<div role="group" dismiss-focus="clear" @click="hide"/>` to clear focus when its click closes the outermost modal. With `clear`, closing a nested layer returns focus to the previous layer.

The Ruvue extension `dismiss-focus="clear-within-modal"` requires `backdrop-focus=1`. When a backdrop click closes its layer, it clears focus even if an outer modal remains open. The outer modal still limits pointer interaction and Tab navigation. Escape still requests cancellation. An `@cancel.prevent` handler can check `tasks.host().document().active_element()` before deciding whether to close the dialog.

A modal `dialog` with both dimensions set to `100%` accepts the Ruvue extension `restore-focus="false"`. This requires `modal-restore-focus=1` and `tab-origin=1`. Closing clears focus without first focusing the opener. Tab resumes at the former dialog position in logical tree order. For Open, dialog, After in that order, Tab goes to After and Shift+Tab goes to Open. Any outer modal still constrains focus. Omit this attribute or set it to `"true"` to keep the default restoration policy.

The Ruvue extension `tab-origin="end"` requires `tab-origin=1` and `tab-origin-end=1` on a viewport modal or a manual popover with `trap-focus`. If the overlay opened without focus or has `restore-focus="false"` and focus remains empty after removal, the next Tab or Shift+Tab targets the last eligible tab stop in the current scope. This one-shot policy adds no DOM node and preserves normal focus restoration. Omit it to keep the logical navigation origin.

Use a role selector for same-name targets, for example `{"assertStyle":{"label":"Settings","role":"Heading","fontSize":20}}`.

### Hover hints

Place `<dialog popover="hint" v-model="shown" width="auto" height="auto" gap="4px">` immediately after the trigger. It defaults to above-center with zero gap when omitted. Put the message inside a noninteractive `<div role="tooltip">`. The hint tracks hover without taking focus or blocking clicks. Escape or replacement sets its model to false before calling `@close`. Only one hint can be open per scene.

A single-root slot forwards `@pointerenter`, `@pointerleave`, `@focus`, `@blur`, `aria-label` and `aria-describedby`. Use a shared model to track the active hint. The candidate event route delivers PointerEvent or FocusEvent projections and rejects boolean parameters. It requires the Ruvis capabilities listed in [the event reference](reference/events.md). Use `ruvue/timers` for delays. Description IDs are merged in order and deduplicated. Reference a mounted `v-show` node for persistent descriptions. CLI tests can use `{"assertHidden":{"label":"Copy link","role":"Tooltip"}}` and the same selector with `assertVisible`.

### Anchored menus

Place the dialog immediately after its trigger in the same container. Set `popover="auto"`. Each dimension accepts positive pixel lengths or `auto` for intrinsic sizing within the viewport. Height also accepts a positive numeric binding. The optional nonnegative pixel gap defaults to 4px. The existing `width="100%"` list without a gap, placement, intrinsic height or autofocus retains trigger focus.

Use `placement="above-center"`, `below-start` or `right-start` to choose the preferred side. The overlay can flip when space is limited. A string binding such as `:placement="position"` repositions the open overlay without resetting focus. Add `autofocus` to move focus once on opening to the first enabled descendant in Tab order. Escape and outside clicks on blank space restore focus. Clicking a different control moves focus to it. A component may bind `v-model` to a writable `defineModel<boolean>` and native dismissal updates the parent.

Use `placement="right-start,left-start,above-center"` to try physical positions in order. On the left or right, use `start` (top), `center` or `end` (bottom). Above or below, use `left`, `center` or `right`. A list must contain at least two entries. Empty entries and logical positions such as `below-start` are invalid in a list. Use the same syntax in a bound string. Choose the order for the intended direction. The anchor's text direction does not reverse it.

The first candidate that fits wins. If none fits, the renderer prefers positions that fit on the main axis and ranks their cross-axis overflow. Otherwise it minimizes total positive overflow, breaking ties in list order. It shifts only along the cross axis, so the main edge may extend past the viewport.

After layout, the Ruvue host extension `element.selected_overlay_candidate()` in Rust or `element.selectedOverlayCandidate()` in JS and TS returns the zero-based `index`, physical `side` (`top`, `right`, `bottom`, `left`) and `align` (`min`, `center`, `max`) before shifting and pixel snapping. Reading does not trigger layout. Expect `None` or `null` without a visible choice, including a single placement or a changed list awaiting layout.

```html
<div role="button" aria-label="Actions" aria-haspopup="menu"
     :aria-expanded="opened" aria-controls="commands" @click="show">
  <text>Actions</text>
</div>
<dialog popover="auto" v-model="opened" width="138px" height="32px" gap="0px">
  <div role="menu" id="commands" aria-label="Commands">
    <div role="menuitem" aria-label="Copy" @click="copy"><text>Copy</text></div>
  </div>
</dialog>
```

Bind `opened` to a writable boolean. Set it to true in `show` and false when a command should close the menu. The first available item receives focus. Up and Down wrap. Home and End move to the first and last items. Escape restores trigger focus. Clicking another focusable control closes the menu and focuses that control. Opening with a pointer preserves pointer focus styling. Tab closes the menu and continues traversal. A menu can contain `group` and `separator`. Use boolean `aria-checked` for `menuitemcheckbox` and `menuitemradio`. Their click handlers own selection and dismissal.

Use `aria-disabled="true"` for a command that should remain focusable without activating. Native `disabled` excludes the control from navigation. Bind `aria-expanded` on buttons independently of selection. `aria-controls` accepts one ID. The native relationship follows the mounted target and clears on removal. Inspect `expanded`, `hasPopup` and `controls` with the CLI. See the [menu scenario](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/menu.json).

### Multi-selection and disclosure

For a list of selected keys, pair a parent `ref<string[]>([])` with a child `defineModel<string[]>({ default: [] })`. Assign a new array, for example `selected.value = [...selected.value, key]`. Scalar arrays of strings, numbers or booleans can travel through named models and typed events. Keep them in script and derive scalar view properties with `computed`. See the [array model](../crates/ruvue-backend-ruvis/tests/fixtures/array-model/App.rv).

Keep the panel and its children mounted and toggle the open class. A height transition can target intrinsic content. Width, height, opacity and transform accept `linear` (the default here), `ease`, `ease-in`, `ease-out`, `ease-in-out` or `cubic-bezier(x1,y1,x2,y2)`. Both x coordinates must be in [0, 1]. Changing direction starts from the sampled height and completion restores the target sizing mode. A resize or `display: none` ends the transition. Use `advanceMs` for deterministic intermediate assertions. See the [disclosure fixture](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Disclosure.rv).

```css
.panel { height: 0px; min-height: 0px; overflow: hidden; transition: height 180ms linear; }
.open { height: auto; }
```

Panel width transitions support dynamic percentages. For two percentage endpoints the ratio follows the containing block. Use `transition: none` to cancel immediately.

```css
.fill { width: 0%; transition: width 300ms ease; }
.reset { transition: none; }
```

## Keyboard and accessible state

Use `@keydown.arrow-down.prevent="next()"` or `@keyup.home="reset()"` to call a method without arguments. Key filters include the four arrows and their up, down, left and right aliases, home, end, page-up, page-down, enter, space, tab, escape, esc, backspace and delete. For a bare listener such as `@keydown="read"`, accept a single `KeyboardEvent`. In Rust read `event.keyboard().key`, `event.keyboard().code`, `event.keyboard().modifiers.shift_key` and `event.keyboard().repeat`. In JS and TS use `event.key`, `event.code`, `event.shiftKey` and `event.repeat`. To pass individual fields, write the call explicitly, for example `@keydown="record($event.code, $event.shiftKey)"`.

Listeners run synchronously along the DOM path for the focused target. A matching `.prevent` cancels a cancelable default action. Ancestor listeners can still observe the event and its `defaultPrevented` flag. Use `.stop` to stop propagation. Check `isComposing` before handling shortcuts during IME composition.

Associate `<label for="read"><text>Allow access</text></label>` with a control carrying `id="read"`. IDs must be unique across mounted nodes. Use `:for` and `:id` for string bindings. Labels stay outside the Tab order. Pressing focuses the target and releasing inside activates it. Give the target its own accessible name.

Clickable labelled divs support button, combobox, option, tab, checkbox, radio and switch roles. Bind checkbox, radio and switch state to boolean `aria-checked`. A checkbox also accepts `mixed`. Space activates on release. Enter has no effect on these three roles.

A `div role="toolbar"` can use `aria-label` or `aria-labelledby`. Child button names remain separate. The default orientation is horizontal. Bind `:aria-orientation` to `"horizontal"` or `"vertical"`. The toolbar receives bubbling key and click events. Navigation and any roving `tabindex` belong to the component.

A `button role="radio"` exposes `aria-checked` while retaining button keyboard behavior. Enter activates on keydown and Space on keyup. An ancestor can read the button's `name` and `value` in a delegated click listener. The application supplies the checked state. See [ToolbarRadio](../tools/events/ToolbarRadio.rv).

Label a group with `aria-label` and give it `role="tablist"` or `role="radiogroup"`. Group members share one sequential stop by default. Arrow keys skip disabled items and wrap. In a tablist, Home and End reach the first and last available items. Horizontal movement follows direction. Tabs use left/right by default or up/down with `aria-orientation="vertical"`. Enter or Space activates a focused tab. Bind `aria-selected` and update it on click. Radio navigation activates the destination immediately. Components own the selection model. Use `tabindex="-1"` to omit an item from sequential entry while retaining explicit focus, or `0` for sequential entry. See [Groups](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Groups.rv).

Use `@focus="entered"` and `@blur="left"` to receive a `FocusEvent`. For methods without arguments write `@focus="entered()"` and `@blur="left()"`. Use `focusin` or `focusout` for bubbling delegation. Moving focus fires blur on the old target before focus on the new one. Clicking the focused target again does not repeat focus. Arrow navigation in a tablist only moves focus by default. To select on focus, update the selection in the focus handler. Tabs require a selection binding. Use `:aria-selected="disabled ? undefined : selected"` to expose an unspecified state as `null` while disabled. Explicit `false` remains distinct. See [TabFocus](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/TabFocus.rv).

A noninteractive `role="separator"` defaults to horizontal. Set `aria-orientation` to `horizontal` or `vertical` using a literal or string binding. The desktop accessibility tree and the CLI expose this direction. Use `orientation` in `assertSemantics`.

Use noninteractive `div` elements with `role="navigation"`, `role="list"` and `role="listitem"` to group links or buttons. The containers preserve child semantics and stay out of the Tab order. Give a navigation landmark a name with `aria-label`. For a breadcrumb button, bind `:aria-current="current ? 'page' : undefined"`. The `current` field in `tree`, `inspect` and `assertSemantics` is a string (`page`, `step`, `location`, `date`, `time`, `true` or `false`) or `null` when omitted or cleared. Windows UI Automation omits explicit `false`.

CSS Lite supports `:first-child`, `:last-child`, `:first-of-type`, `:last-of-type` and the fixed second position `:nth-child(2)` on rendered elements. Siblings are counted after slot projection, conditional rendering and keyed row expansion. Type means the rendered source tag, independent of the component name or class. Hidden `v-show` nodes count. Removed `v-if` nodes do not. Inline text runs have no separate sibling positions.

The child combinator `>` matches only the immediate rendered parent. For example, `.box > :deep(.edge:nth-child(2))` selects the second child when it has class `edge`, including a projected component root. An intervening wrapper prevents the match. A space alone matches descendants at any depth.

A `<div role="group" @click="activate">` handles primary pointer presses released on the same group. Pressing ordinary content clears focus. The group stays outside the Tab order. Provide an independently named keyboard control inside it. Child controls handle their own clicks, and disabled controls block clicks through to the group. Bind `:disabled` to suppress the group handler independently. Use `:focus-within:input-modality(keyboard)` for a keyboard focus ring around the group. Test with `clickAt` or `pointerDown` and `pointerUp`. A named click does not activate a group.

For a toggle button, bind `<button :aria-pressed="pinned" @click="toggle">Pin</button>` and update the boolean in the handler. The role remains `Button`. In `tree`, `inspect` and `assertSemantics`, `ariaPressed` is the persistent value or `null` for an ordinary button. The separate `pressed` field in inspection tracks the active input gesture.

Rust `Option<bool>` props and getters preserve all three `aria-pressed` states. `None` removes the attribute, `Some(false)` exposes an unpressed toggle, and `Some(true)` exposes a pressed toggle. See [OptionalPressed](../tools/events/OptionalPressed.rv).

On a toolbar, `aria-disabled` describes the group to assistive technologies. Descendants inherit the state unless they explicitly set it to false. Native `disabled` still takes precedence. The container attribute alone leaves Tab navigation and button activation intact. The application must guard actions it wants to suppress. See [DisabledScope](../tools/events/DisabledScope.rv) and [TagNames](../tools/events/TagNames.rv).


For controlled input and textarea edits, pair `:value="display"` with `@input="edit"`. The method receives the input event. Read the proposed text from `event.target.value` in JS or TS and `event.target().value` in Rust. Use `@input="edit($event.target.value)"` for a method that takes only the string. Update the state that drives the display to accept the edit. Keeping it unchanged restores the old value. Use this pair separately from `v-model`. Optional numeric spinbutton props preserve an absent bound and distinguish it from zero. For fractional steps use `ref<number>(2)` and `defineModel<number>()`. See the [controlled editor](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/ControlledEditor.rv).

A single-line text input can use `role="spinbutton"` with optional finite `aria-valuemin`, `aria-valuemax`, `aria-valuenow` and a formatted `aria-valuetext`. Omitted bounds stay unset. The model holds the editable string. The component handles stepping and validation. Use a zero-argument `@blur` handler on an input or textarea to commit edits when focus moves. Pending model updates precede blur, which precedes the next button click. See the [spin button fixture](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Spin.rv).

A labelled `progressbar` supports finite `aria-valuemin` and `aria-valuemax` (defaults 0 and 100), an optional in-range `aria-valuenow` and optional `aria-valuetext`. Omit the current value for indeterminate progress.

A combobox accepts boolean aria-expanded and string aria-valuetext. Options accept boolean aria-selected. Colon bindings update these properties. When an expanded single selector explicitly handles Tab, the first Tab or Shift+Tab runs the close handler and preserves focus. After collapse, traversal resumes. The component commits the highlighted value and updates state. See the [key fixture](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Choice.rv). CSS color applies to editor text and caret without discarding history when the color changes.

[Images](images.md)
