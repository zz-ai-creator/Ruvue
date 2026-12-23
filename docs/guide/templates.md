# Templates and reactive values

[简体中文](templates.zh-CN.md) · [Docs](../README.md)

Use `.rv` for new work. Explicit `.vue` and legacy `.ruvue` paths remain valid. A component has one outer template, an optional script and optional styles. Use `window` at the app root. Child components return content.

The literal `window` attribute `tab-boundary` controls non-modal Tab and Shift+Tab at the first and last focusable controls. The default `exit` clears focus. Use `cycle` to wrap to the other end, or `stop` to keep focus at the boundary. Modal dialogs retain their own focus scope.

## Template reference and Vue comparison

See Vue’s [template syntax](https://vuejs.org/guide/essentials/template-syntax.html), [built-in directives](https://vuejs.org/api/built-in-directives.html), [special elements](https://vuejs.org/api/built-in-special-elements.html) and [special attributes](https://vuejs.org/api/built-in-special-attributes.html). The tables describe Ruvue components with `lang="rust"`. Files ending in `.vue` follow the same native template rules. Choosing TS does not add a browser DOM.

| Vue pattern | Native Ruvue support | Migration |
| --- | --- | --- |
| `{{ message }}`, `:disabled`, `@click` | Supported | Move business logic into getters and actions. |
| `v-if` and `v-for` on one node | Separate nodes required | Move one directive onto a surrounding `<template>`. |
| Unkeyed lists or object iteration | Keyed rows required | Prepare a vector of records with stable IDs in the script. |
| `v-model.trim`, `v-model.number` | These two modifiers are unsupported | Validate and convert in `@input` before committing. |
| `<slot :item="row"/>` | Read-only data on static default and named slots | Read row fields using `<template #default="{ item }">`. |
| `<component :is="kind">` | No dynamic component types | Import candidates statically and choose a branch. |
| `v-html` | No browser DOM | Display text or compose supported inline tags. |

### Built-in tags

Follow a tag link for attributes, events, defaults and permitted children. Tag names are case-sensitive.

<!-- native-tags -->

| Category | Native tags |
| --- | --- |
| Window and layout | [`window`](../reference/elements.md#window) [`div`](../reference/elements.md#div) [`section`](../reference/elements.md#section) [`article`](../reference/elements.md#article) [`header`](../reference/elements.md#header) [`footer`](../reference/elements.md#footer) [`main`](../reference/elements.md#main) [`aside`](../reference/elements.md#aside) [`figure`](../reference/elements.md#figure) [`figcaption`](../reference/elements.md#figcaption) [`blockquote`](../reference/elements.md#blockquote) [`address`](../reference/elements.md#address) [`hgroup`](../reference/elements.md#hgroup) [`dl`](../reference/elements.md#dl) [`dt`](../reference/elements.md#dt) [`dd`](../reference/elements.md#dd) [`search`](../reference/elements.md#search) [`ul`](../reference/elements.md#ul) [`ol`](../reference/elements.md#ol) [`li`](../reference/elements.md#li) |
| Text and navigation | [`nav`](../reference/elements.md#nav) [`a`](../reference/elements.md#a) [`text`](../reference/elements.md#text) [`span`](../reference/elements.md#span) [`strong`](../reference/elements.md#strong) [`b`](../reference/elements.md#b) [`em`](../reference/elements.md#em) [`i`](../reference/elements.md#i) [`u`](../reference/elements.md#u) [`ins`](../reference/elements.md#ins) [`small`](../reference/elements.md#small) [`mark`](../reference/elements.md#mark) [`code`](../reference/elements.md#code) [`kbd`](../reference/elements.md#kbd) [`samp`](../reference/elements.md#samp) [`var`](../reference/elements.md#var) [`cite`](../reference/elements.md#cite) [`abbr`](../reference/elements.md#abbr) [`time`](../reference/elements.md#time) [`data`](../reference/elements.md#data) [`dfn`](../reference/elements.md#dfn) [`p`](../reference/elements.md#p) [`br`](../reference/elements.md#br) [`hr`](../reference/elements.md#hr) [`h1`](../reference/elements.md#h1) [`h2`](../reference/elements.md#h2) [`h3`](../reference/elements.md#h3) [`h4`](../reference/elements.md#h4) [`h5`](../reference/elements.md#h5) [`h6`](../reference/elements.md#h6) |
| Tables | [`table`](../reference/elements.md#table) [`thead`](../reference/elements.md#thead) [`tbody`](../reference/elements.md#tbody) [`tr`](../reference/elements.md#tr) [`th`](../reference/elements.md#th) [`td`](../reference/elements.md#td) |
| Forms and state | [`form`](../reference/elements.md#form) [`label`](../reference/elements.md#label) [`input`](../reference/elements.md#input) [`textarea`](../reference/elements.md#textarea) [`button`](../reference/elements.md#button) [`switch`](../reference/elements.md#switch) [`select`](../reference/elements.md#select) [`option`](../reference/elements.md#option) [`progress`](../reference/elements.md#progress) [`fieldset`](../reference/elements.md#fieldset) [`legend`](../reference/elements.md#legend) [`output`](../reference/elements.md#output) [`details`](../reference/elements.md#details) [`summary`](../reference/elements.md#summary) |
| Overlays and graphics | [`dialog`](../reference/elements.md#dialog) [`img`](../reference/elements.md#img) [`svg`](../reference/elements.md#svg) [`canvas`](../reference/elements.md#canvas) [`drawing`](../reference/elements.md#drawing) [`surface`](../reference/elements.md#surface) |

<!-- /native-tags -->

`<template>` encloses the view or groups children. `<slot>` projects content. Neither adds a layout box. Names such as `<Panel>` come from component imports. `<script>` and `<style>` are file blocks. These names are outside the native tag count.

### Built-in element behavior

HTML attribute names and supported literal enumerations use ASCII case folding. Keep XML opening and closing tags consistent. Imported components and PascalCase primitives keep their prop spelling. Values such as IDs, class tokens, paths, labels and expression source retain case. For built-ins, className maps to class and htmlFor on labels maps to for. Static data-* and title remain selector metadata. A bound data-* needs a matching CSS equality selector. A window title is the desktop caption. Other titles do not create tooltips.

- Inline emphasis, citations and variables use italics. Underline and insertion runs use underlining. Small uses a smaller font. Code, sample, keyboard and mark preserve type selectors without per-run font families or backgrounds. The time and data elements preserve datetime and value as metadata.
- Block aliases preserve the original tag for style matching. Lists expose list and listitem roles without markers or counters. Fieldset exposes a group. Name it explicitly with aria-label or aria-labelledby. Legend remains a block. Set disabled on individual controls. Output renders bound content without calculating or announcing it.
- A list can move focus among items or keep focus on its owner. For item focus, bind `tabindex` on each `li`. A Rust getter returning `Option<i32>` can omit it. For owner focus, put `tabindex="0"` and `:aria-activedescendant` on the listbox or menu and give each option a unique ID. Update the active ID from the keyboard handler. Selection changes separately. The handler must enforce any restriction expressed by `aria-disabled`.
- Search, email, url and tel use the single-line text editor. They do not validate or submit special values. Positive integer size, rows and cols provide fallback dimensions using the existing editor metrics. CSS sizes win. An input checkbox keeps its boolean model while indeterminate or :indeterminate supplies the mixed presentation.
- A single static autofocus control requests focus on mount. Hidden removes a box from layout. A boolean :hidden updates it. Do not combine with v-show. Aria-hidden keeps the visible box and hides its accessible subtree. Aria-current requires a semantic target. Aria-description supplies a direct description when aria-describedby has no resolved text. Explicit role=heading on a noninteractive div defaults to level 2. Literal aria-level accepts 1–6 there and on h1–h6 without changing the tag's typography.
- Focus and blur need a focusable target. Pointer enter and leave report boundary crossings. Editor @input supports controlled text. The [event host](../reference/events.md) dispatches @wheel before scrolling. Use @wheel.prevent to cancel the default scroll. @scroll reports actual offset changes. Listen on an ancestor with @scroll.capture.

`div` defaults to block layout. For a row use `display: flex; flex-direction: row`. Use `p` with `span`, `strong`, `b` and `br` for inline text. Use `canvas` for immediate drawing, `drawing` for retained graphics, and `surface` for external windows, bitmaps or textures. See [graphics](graphics.md).

### 10 Rust template directives

Run the [pure Rust example](../../examples/template-syntax/Rust.rv). It starts at `Empty`. Click **Save** to see `Ready` and the first row, then **Again** to bring the total to 2.

```sh
ruvue test examples/template-syntax/Rust.rv --engine native --scenario examples/template-syntax/smoke.json
```

| Directive | Fragment | Behavior and limits |
| --- | --- | --- |
| `v-text` | `<text v-text="summary"/>` | Display a value on an empty text-bearing element. Use `<text>Total {{ count }}</text>` for mixed text. |
| `v-bind` | `v-bind:disabled="busy"` or `:disabled="busy"` | Use `:disabled` for a field of the same name. Object syntax such as `v-bind="{ disabled: busy }"` needs static keys. |
| Dynamic native event | Rust `v-on:[name].once="record($event.type)"`, TS `@[name].once="record"` | A string field selects a registered event. An empty string removes the listener. Changing the name resets this listener’s `.once` only. Use `Event` in TS. Dynamic and static standard listeners share the fields described below. |
| `v-on` | `v-on:click="save()"` or `@click="save()"` | Accepts action arguments and `v-on="{ click: () => save() }"`. Rust, TS and JS accept literal maps with static keys. In `<Emitter v-on="{ select: both, click: both }"/>`, both declared events forward all arguments. Use a zero-argument arrow to discard them. TS and JS also accept `v-on="listeners"` with `const listeners = { select: both }`. Keys are fixed at compile time. The current function is read on each call. Rust uses the inline map. Computed keys and spreads are unsupported. |
| `v-model.lazy` | `<input aria-label="Title" v-model.lazy="title"/>` | On the event-capable host, text inputs commit on Enter or blur. Textareas commit on blur. Use `@input="observe($event.target.value)"` for the draft. [Rust](../../tools/events/Lazy.rv) · [TS](../../tools/events/LazyTS.rv) |
| `v-model` | `<input v-model="draft"/>` or `<Editor v-model:title="title"/>` | Bind a writable target of the expected type. The default child model maps to `Models.model_value`. Declare named models on the child. |
| `v-if` | `<template v-if="ready">…</template>` | Requires a boolean. Leaving the branch unmounts its children. Keep `v-for` on a separate node. |
| `v-else-if` | `<text v-else-if="busy">Loading</text>` | Place immediately after `v-if` or `v-else-if`. |
| `v-else` | `<text v-else>Empty</text>` | End an adjacent branch chain without an expression. |
| `v-show` | `<div v-show="expanded">…</div>` | Hiding preserves the instance and local state. Unavailable on the root window. |
| `v-for` | `v-for="(row, i) in rows" :key="row.id"` | Use `in` or `of` with scalar or record vectors, nested rows or integer ranges. Stable keys are required. |
| `v-slot` | `<template #hint>…</template>` | Long form `v-slot:hint`. Use `<slot name="hint"/>` for named content, `<slot/>` for default content and `$slots.hint` to check presence. |

### Native event snapshots

Rust can pass `record($event.type, $event.target.id, $event.currentTarget.id, $event.eventPhase)`. TS and JS methods read these fields on the event argument. Both paths also project `timeStamp` (milliseconds from the first router mount), `bubbles`, `cancelable`, `defaultPrevented`, `composed` and `isTrusted`. Rust receives both numbers as `f64`. Anonymous targets have an empty ID.

The UI thread samples cancellation at each listener after its modifiers. An earlier capture listener can see `false` and a later bubble listener `true` for the same click. The script callback receives a queued snapshot. Use `.prevent` or a standalone `@click="$event.preventDefault()"` for synchronous cancellation. Rust, TS and JS templates can also call `$event.stopPropagation()` or `$event.stopImmediatePropagation()`. Join control calls with semicolons. The first stop method allows other listeners on the same target and phase. The second stops them too. Passive listeners cannot cancel. To combine cancellation with a queued method, write `@click.prevent="save()"`. Calls inside worker methods cannot control the completed dispatch. On return, the script snapshot clears `currentTarget` and resets `eventPhase` to zero. The current router marks events as untrusted. See [Rust](../../tools/events/Common.rv) and [TypeScript](../../tools/events/CommonTS.rv).

For a logical path, use `@click="record($event.composedPath())"` with `fn record(&mut self, path: EventPath)` in [Rust](../../tools/events/Path.rv). `path.ids()` runs from target to root. `path.current_index()` identifies the current listener even when IDs are empty or repeated. Rust handlers without an `EventPath` argument skip path serialization. [TypeScript](../../tools/events/PathTS.rv) and JS receive a fresh array on each `e.composedPath()` call. Its entries are snapshots with IDs. The target and current entries share identity with `e.target` and `e.currentTarget` within that callback. After return the method yields an empty array. Browser document nodes and shadow roots are outside this native path.

### Expressions, special attributes and Vue differences

| Feature | Ruvue syntax and limits |
| --- | --- |
| Reading | `{{ row.title }}`, `{{ rows.length }}`, `{{ rows[0].title }}`. Guard indices. String length counts UTF-16 code units. |
| Operators | `count + 1`, `count === 0`, `!busy`, `ready && enabled`, `ok ? 'Yes' : 'No'`. |
| Classes and styles | `:class="[tone, { active: selected }]"`, `:style="{ width: width, color: ink }"`. Numeric lengths use logical pixels. See [dynamic style properties](../reference/capabilities.json). |
| List identity | In `v-for="(n, i) of count" :key="n"`, `n` starts at 1 and `i` at 0. Each range declaration allows 65,536 rows per update across all parents. Negative counts, object iteration, destructuring and index keys are unsupported. |
| Components | `ref="panel"` references a component and reads committed snapshots. Use `Props` for inputs, `Models` for writes and `Emit` for events. See [components and slots](components.md). |
| Unsupported | `v-html`, `v-pre`, `v-once`, `v-memo`, `v-cloak`, custom directives, dynamic arguments other than supported event listeners, model modifiers other than text `.lazy`, dynamic slot names, nested destructuring and slot parameter defaults, DOM element references and `<component :is="…">`. |
| Alternatives | Keep optional chaining, nullish coalescing, arbitrary calls and assignments in scripts. Derive display values with a Rust getter or TS `computed`. Convert input through `:value` and `@input`. Select statically imported components with branches. |

### Choosing a script

Pure Rust components need no JS engine. TS and JS use QuickJS or V8. Both paths support interpolation, bindings, events and models. The CLI lists `v-bind`, `v-on`, `v-model`, `v-if`, `v-for` and `v-show` for the general script path. Check the script contract before using other Rust features in TS. Extract a child for nested TS lists and derive conditions with `computed`. See [paired examples](../reference/syntax.md) and [Rust template constraints](../native-views.md).

Run `ruvue capabilities --json` to inspect `rustView` and `ruvue inspect input --json` for an individual control. Run `ruvue check` followed by `ruvue test` with an interaction scenario.

## How state updates the view

Click **Increment**. The `@click` binding calls `increment`, which changes `count`. The template reads `{{ summary }}` to display the derived value. Turn on **Double**. The `v-model` binding writes `true` to `enabled`, `:class` adds the `on` class and `summary` updates. The stored count stays the same.

Runtime binding works without a watcher. CSS media queries respond to viewport changes, while [`--watch` hot reload](reload.md) applies compatible source edits. Test these three behaviors separately.

### One template, two scripts

These excerpts come from the [Rust](../../examples/counter/Rust.rv) and [TypeScript](../../examples/counter/Counter.rv) components. Pair the template with one script. The complete files also include scoped CSS.

```vue
<template>
  <window title="Counter" width="520px" height="240px" class="app">
    <div class="page">
      <text class="title">Counter</text>
      <text>{{ summary }}</text>
      <div class="row">
        <switch class="action" :class="{ on: enabled }" v-model="enabled" aria-label="Double"><text>Double</text></switch>
        <div class="action flexLayout" @click="increment()" aria-label="Increment"><text>Increment</text></div>
      </div>
    </div>
  </window>
</template>
```

In Rust, read state with `&self` and change it in an action with `&mut self`. Bind the getter as `summary`. Calling `summary()` in the display expression is unsupported. Keep getters free of side effects and avoid relying on their evaluation count.

```vue
<script lang="rust">
#[derive(Default)]
struct State {
    count: i32,
    enabled: bool,
}

impl State {
    fn summary(&self) -> String {
        let value = if self.enabled { self.count.saturating_mul(2) } else { self.count };
        format!("Value: {value}")
    }

    fn increment(&mut self) {
        self.count = self.count.saturating_add(1);
    }
}
</script>
```

In TypeScript, use `ref` for mutable values and `computed` for derived values. Access refs through `.value` in the script and by name in the template.

```vue
<script setup lang="ts">
const count = ref(0)
const enabled = ref(false)
const history = []
const doubled = computed<number>(() => count.value * 2)
const summary = computed<string>(() => {
  const value = enabled.value ? doubled.value : count.value
  return `Value: ${value}`
})
function increment() {
  history.push(1)
  count.value = history.reduce((a, b) => a + b, 0)
}
</script>
```

### Verify the update

Run the [same scenario](../../examples/counter/smoke.json) from the repository root. Both implementations should display `Value: 0` → `Value: 1` → `Value: 2` → `Value: 4`. The final step checks that another increment still updates the derived value after the switch changes.

```sh
ruvue test examples/counter/Rust.rv --engine native --scenario examples/counter/smoke.json
ruvue test examples/counter/Counter.rv --engine quickjs --scenario examples/counter/smoke.json
ruvue test examples/counter/Counter.rv --engine v8 --scenario examples/counter/smoke.json
```

## Choosing a Rust template binding

| Intent | Syntax | Constraint |
|---|---|---|
| Display a derived value | `{{ summary }}` | A read-only getter cannot be a `v-model` target. |
| Bind an attribute | `:disabled="tasks.length === 0"` | Conditions require booleans. Avoid implicit truthiness. |
| Edit a value | `<input v-model="draft"/>` | Bind text to a writable string and switches to writable booleans. Declare writable component models in `Models`. `Props` are read-only. |
| Validate or reject input | `<input :value="draft" @input="edit($event.target.value)"/>` | `$event` is an InputEvent. Pass the current text through `target.value`. Decide whether to commit it in the Rust action. |
| Invoke an action | `@click="toggle(task.id)"` | Match declared argument types. Keep assignments, function calls and complex calculations in the script. |
| Read the first row | `v-if="tasks.length > 0"` | Read `tasks[0].title` inside the guarded branch to handle an empty list. |

Display expressions support fields, integer arithmetic, same-type comparisons, boolean short-circuiting, string concatenation and ternaries. Integer division truncates toward zero. Avoid arbitrary JS, optional chaining and nullish coalescing in interpolation. See the [Rust view contract](../native-views.md).

## List identity and conditional branches

Rust supports nested keyed loops. Keys must be stable integers or nonempty strings unique among siblings. Index keys and two-way edits of key fields are rejected. Child state follows keys on reorder. For nested repetition in JS/TS, extract a child component.

```vue
<div v-for="(task, index) in tasks" :key="task.id">
  <text :class="{ done: task.done }">{{ index + 1 }}. {{ task.title }}</text>
  <button @click="toggle(task.id)">{{ task.done ? 'Undo' : 'Finish' }}</button>
</div>
```

In [Tasks](../../examples/rust-tasks/App.rv), the action mutates Rust state. The template projects values into text and attributes. Use a stable key that follows the task during reordering. Avoid an index as identity when items can move. Keep complex calculations in read-only Rust getters.

A getter derives a value when the view reads it. Do not rely on a particular evaluation count or perform I/O there. Test the committed view after the action. Editing CSS during watch exercises document replacement, while changing window width exercises layout. Neither checks a model write. Try the [write failure](workflow.md).
