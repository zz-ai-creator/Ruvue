# Element reference

[简体中文](elements.zh-CN.md) · [Docs](../README.md) · [JSON](capabilities.json)

Generated from `ruvue inspect`. Content flags describe the grammar. See each restriction before combining children. The CLI examples are fragments.

Window and layout · [window](#window) [div](#div) [section](#section) [article](#article) [header](#header) [footer](#footer) [main](#main) [aside](#aside) [figure](#figure) [figcaption](#figcaption) [blockquote](#blockquote) [address](#address) [hgroup](#hgroup) [dl](#dl) [dt](#dt) [dd](#dd) [search](#search) [ul](#ul) [ol](#ol) [li](#li)

Text and navigation · [nav](#nav) [a](#a) [text](#text) [span](#span) [strong](#strong) [b](#b) [em](#em) [i](#i) [u](#u) [ins](#ins) [small](#small) [mark](#mark) [code](#code) [kbd](#kbd) [samp](#samp) [var](#var) [cite](#cite) [abbr](#abbr) [time](#time) [data](#data) [dfn](#dfn) [p](#p) [br](#br) [hr](#hr) [h1](#h1) [h2](#h2) [h3](#h3) [h4](#h4) [h5](#h5) [h6](#h6)

Tables · [table](#table) [thead](#thead) [tbody](#tbody) [tr](#tr) [th](#th) [td](#td)

Forms and state · [form](#form) [label](#label) [input](#input) [textarea](#textarea) [button](#button) [switch](#switch) [select](#select) [option](#option) [progress](#progress) [fieldset](#fieldset) [legend](#legend) [output](#output) [details](#details) [summary](#summary)

Overlays and graphics · [dialog](#dialog) [img](#img) [svg](#svg) [canvas](#canvas) [drawing](#drawing) [surface](#surface)

## Window and layout

### window

Attributes · `title` `width` `height` `tab-boundary` `@resize` `@fullscreenchange` `@fullscreenerror` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `aria-hidden` `aria-busy` `aria-description` `:data-*` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

- defaults · `{"display": "flex", "flexDirection": "column", "tab-boundary": "exit"}`
- content · `{"elements": true, "mixed": false, "text": false}`
- layoutTag · `window`
- attributeAliases · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

Use one application root. Set window dimensions in integer pixels.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### div

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `aria-level` `className` `@dblclick` `@contextmenu` `@scroll` `@scrollend` `scrollbars` `windowing` `aria-sort` `:aria-sort`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "ariaSort": "aria-sort", "className": "class"}`
- headingLevels · `[1, 2, 3, 4, 5, 6]`
- pointerGestures · `{"arguments": ["$event.clientX", "$event.clientY"], "events": ["dblclick", "contextmenu"], "requires": "raw-input 1, edit-preview 1, motion-events 1, activation-preview 1", "units": "logical client px"}`
- scrollbars · `{"default": "none", "dynamic": false, "values": ["none", "auto"]}`
- windowing · `{"default": "none", "dynamic": false, "limit": "one vertical viewport with a direct keyed fixed-height repeat", "values": ["none", "fixed"]}`

Use display: flex for flex layout. Inline content supports text, span and br.

Use separate text nodes when combining text with child elements.

A noninteractive role=heading defaults to level 2. Literal aria-level accepts 1 through 6.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

```vue
<div><div>First</div><div>Second</div></div>
```

### section

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### article

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### header

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### footer

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### main

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### aside

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### figure

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### figcaption

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### blockquote

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `cite` `className`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### address

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "fontStyle": "italic", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Use display: flex for flex layout. Inline content supports text, span and br.

Use separate text nodes when combining text with child elements.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### hgroup

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### dl

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### dt

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### dd

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### search

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### ul

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static", "role": "list"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

List and listitem accessibility roles. No automatic bullets, counters or numbering.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### ol

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static", "role": "list"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

List and listitem accessibility roles. No automatic bullets, counters or numbering.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### li

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static", "role": "listitem"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

List and listitem accessibility roles. No automatic bullets, counters or numbering.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

## Text and navigation

### nav

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static", "role": "navigation"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Use display: flex for flex layout. Inline content supports text, span and br.

Use separate text nodes when combining text with child elements.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### a

Attributes · `href` `@click` `aria-label` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"role": "link"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- requiredAttributes · `["href"]`
- activation · `["click", "Enter"]`
- layoutTag · `a`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Standalone anchor with literal or bound href. An optional Rust getter may omit the address. Handle navigation explicitly in the application.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

```vue
<a href="help" @click="openHelp()">Help</a>
```

### text

Attributes · `text` `:text` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

- content · `{"elements": false, "mixed": false, "text": true}`
- layoutTag · `text`
- attributeAliases · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

Provide one text value through content or the text attribute.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### span

Attributes · `class` `data-*` `title` `className`

- defaults · `{"display": "inline"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### strong

Attributes · `class` `data-*` `title` `className`

- defaults · `{"display": "inline", "fontWeight": 700}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### b

Attributes · `class` `data-*` `title` `className`

- defaults · `{"display": "inline", "fontWeight": 700}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### em

Attributes · `class` `data-*` `title` `className`

- defaults · `{"display": "inline", "fontStyle": "italic"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### i

Attributes · `class` `data-*` `title` `className`

- defaults · `{"display": "inline", "fontStyle": "italic"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### u

Attributes · `class` `data-*` `title` `className`

- defaults · `{"display": "inline", "textDecoration": "underline"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### ins

Attributes · `class` `data-*` `title` `datetime` `cite` `className`

- defaults · `{"display": "inline", "textDecoration": "underline"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### small

Attributes · `class` `data-*` `title` `className`

- defaults · `{"display": "inline", "fontSize": "83.3333%"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### mark

Attributes · `class` `data-*` `title` `className`

- defaults · `{"display": "inline"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Inline text run. No independent highlight background or per-run font family.

### code

Attributes · `class` `data-*` `title` `className`

- defaults · `{"display": "inline"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Inline text run. No independent highlight background or per-run font family.

### kbd

Attributes · `class` `data-*` `title` `className`

- defaults · `{"display": "inline"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Inline text run. No independent highlight background or per-run font family.

### samp

Attributes · `class` `data-*` `title` `className`

- defaults · `{"display": "inline"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Inline text run. No independent highlight background or per-run font family.

### var

Attributes · `class` `data-*` `title` `className`

- defaults · `{"display": "inline", "fontStyle": "italic"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### cite

Attributes · `class` `data-*` `title` `className`

- defaults · `{"display": "inline", "fontStyle": "italic"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### abbr

Attributes · `class` `data-*` `title` `className`

- defaults · `{"display": "inline"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### time

Attributes · `class` `data-*` `title` `datetime` `className`

- defaults · `{"display": "inline"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### data

Attributes · `class` `data-*` `title` `value` `className`

- defaults · `{"display": "inline"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### dfn

Attributes · `class` `data-*` `title` `className`

- defaults · `{"display": "inline", "fontStyle": "italic"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### p

Attributes · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

- defaults · `{"display": "block"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `p`
- attributeAliases · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Use text, static span classes and br for inline content.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### br

Attributes · —

- content · `{"elements": false, "mixed": false, "text": false}`
- layoutTag · `br`

Empty line break within text.

### hr

Attributes · `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "role": "separator"}`
- content · `{"elements": false, "mixed": false, "text": false}`
- layoutTag · `hr`
- attributeAliases · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

Empty separator.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### h1

Attributes · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `draggable` `:draggable` `aria-level` `className`

- defaults · `{"display": "block", "level": 1, "role": "heading"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `h1`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`
- headingLevels · `[1, 2, 3, 4, 5, 6]`

Use text, static span classes and br for inline content.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### h2

Attributes · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `draggable` `:draggable` `aria-level` `className`

- defaults · `{"display": "block", "level": 2, "role": "heading"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `h2`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`
- headingLevels · `[1, 2, 3, 4, 5, 6]`

Use text, static span classes and br for inline content.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### h3

Attributes · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `draggable` `:draggable` `aria-level` `className`

- defaults · `{"display": "block", "level": 3, "role": "heading"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `h3`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`
- headingLevels · `[1, 2, 3, 4, 5, 6]`

Use text, static span classes and br for inline content.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### h4

Attributes · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `draggable` `:draggable` `aria-level` `className`

- defaults · `{"display": "block", "level": 4, "role": "heading"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `h4`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`
- headingLevels · `[1, 2, 3, 4, 5, 6]`

Use text, static span classes and br for inline content.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### h5

Attributes · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `draggable` `:draggable` `aria-level` `className`

- defaults · `{"display": "block", "level": 5, "role": "heading"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `h5`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`
- headingLevels · `[1, 2, 3, 4, 5, 6]`

Use text, static span classes and br for inline content.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### h6

Attributes · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `draggable` `:draggable` `aria-level` `className`

- defaults · `{"display": "block", "level": 6, "role": "heading"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `h6`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`
- headingLevels · `[1, 2, 3, 4, 5, 6]`

Use text, static span classes and br for inline content.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

## Tables

### table

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static", "role": "table"}`
- content · `{"elements": true, "mixed": false, "text": false}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Requires fixed-table=1, a non-auto width, table-layout: fixed and border-collapse: collapse.

Use thead or tbody around rows. Equal columns, middle alignment and solid row bottom separators only.

Use scope=col or scope=row on th. No automatic column measurement, spanning cells or general border conflict resolution.

```vue
<table style="width:100%;table-layout:fixed;border-collapse:collapse" aria-label="Files"><thead><tr><th scope="col">Name</th></tr></thead><tbody><tr><td>Notes</td></tr></tbody></table>
```

### thead

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static", "role": null}`
- content · `{"elements": true, "mixed": false, "text": false}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Requires fixed-table=1, a non-auto width, table-layout: fixed and border-collapse: collapse.

Use thead or tbody around rows. Equal columns, middle alignment and solid row bottom separators only.

Use scope=col or scope=row on th. No automatic column measurement, spanning cells or general border conflict resolution.

### tbody

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static", "role": null}`
- content · `{"elements": true, "mixed": false, "text": false}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Requires fixed-table=1, a non-auto width, table-layout: fixed and border-collapse: collapse.

Use thead or tbody around rows. Equal columns, middle alignment and solid row bottom separators only.

Use scope=col or scope=row on th. No automatic column measurement, spanning cells or general border conflict resolution.

### tr

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static", "role": "row"}`
- content · `{"elements": true, "mixed": false, "text": false}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Requires fixed-table=1, a non-auto width, table-layout: fixed and border-collapse: collapse.

Use thead or tbody around rows. Equal columns, middle alignment and solid row bottom separators only.

Use scope=col or scope=row on th. No automatic column measurement, spanning cells or general border conflict resolution.

### th

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className` `scope` `aria-sort` `:aria-sort`

- defaults · `{"display": "block", "position": "static", "role": "columnheader"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "ariaSort": "aria-sort", "className": "class"}`

Requires fixed-table=1, a non-auto width, table-layout: fixed and border-collapse: collapse.

Use thead or tbody around rows. Equal columns, middle alignment and solid row bottom separators only.

Use scope=col or scope=row on th. No automatic column measurement, spanning cells or general border conflict resolution.

### td

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static", "role": "cell"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Requires fixed-table=1, a non-auto width, table-layout: fixed and border-collapse: collapse.

Use thead or tbody around rows. Equal columns, middle alignment and solid row bottom separators only.

Use scope=col or scope=row on th. No automatic column measurement, spanning cells or general border conflict resolution.

## Forms and state

### form

Attributes · `aria-label` `aria-labelledby` `@submit` `@submit.prevent` `@reset` `@reset.prevent` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "role": "form"}`
- content · `{"elements": true, "mixed": false, "text": false}`
- layoutTag · `form`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Local actions only. Use a named submit handler. Nested forms and network submission are unavailable.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

```vue
<form aria-label="Search" @submit.prevent="search"><button>Search</button></form>
```

### label

Attributes · `for` `aria-label` `accessible-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `htmlFor` `className`

- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- requiredAttributes · `["for"]`
- layoutTag · `label`
- attributeAliases · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class", "htmlFor": "for"}`

Use for with a target id. Activation is delegated to that control.

Use separate text nodes when combining text with child elements.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

```vue
<label for="query">Search</label>
```

### input

Attributes · `name` `v-model` `aria-label` `accessible-label` `required` `readonly` `disabled` `:disabled` `placeholder` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `@keydown` `@keyup` `type` `checked` `value` `@change` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `@input` `:value` `draggable` `:draggable` `autofocus` `size` `indeterminate` `:indeterminate` `className`

- defaults · `{"disabled": false, "multiline": false, "readonly": false, "required": false, "type": "text"}`
- content · `{"elements": false, "mixed": false, "text": false}`
- types · `["text", "password", "checkbox", "radio", "range", "search", "email", "url", "tel"]`
- models · `{"checkbox": "boolean", "email": "string", "password": "string", "radio": "string", "search": "string", "tel": "string", "text": "string", "url": "string"}`
- layoutTag · `input`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Editors accept a writable string model or a local initial value. Provide an accessible name through aria-label, aria-labelledby or an associated label.

Use text or password for single-line editors, checkbox for a boolean and radio for a string choice. Range supports min, max, step, value and input/change listeners. Use textarea for multiple lines.

Positive integer size on input and rows/cols on textarea set editor fallback dimensions. CSS sizes take priority.

Search, email, url and tel use the plain text editor. No validation or special keyboard. Indeterminate controls checkbox presentation independently of the boolean model.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

```vue
<input type="text" v-model="query" aria-label="Search" />
```

### textarea

Attributes · `name` `v-model` `aria-label` `accessible-label` `required` `readonly` `disabled` `:disabled` `placeholder` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `@keydown` `@keyup` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `@input` `:value` `draggable` `:draggable` `autofocus` `rows` `cols` `className`

- defaults · `{"disabled": false, "multiline": true, "readonly": false, "required": false, "resize": "both"}`
- content · `{"elements": false, "mixed": false, "text": true}`
- layoutTag · `textarea`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Editors accept a writable string model or a local initial value. Provide an accessible name through aria-label, aria-labelledby or an associated label.

CSS resize accepts both, none, horizontal and vertical.

Omit type. Use plain initial text or a string v-model.

Positive integer size on input and rows/cols on textarea set editor fallback dimensions. CSS sizes take priority.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

```vue
<textarea v-model="notes" aria-label="Notes" />
```

### button

Attributes · `type` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `aria-labelledby` `aria-describedby` `aria-pressed` `aria-expanded` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `popovertarget` `popovertargetaction` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `autofocus` `className` `@dblclick` `@contextmenu`

- defaults · `{"alignItems": "center", "disabled": false, "display": "flex", "flexDirection": "row", "justifyContent": "center", "role": "button", "type": "submit"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- activation · `["click", "Enter", "Space"]`
- layoutTag · `button`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`
- pointerGestures · `{"arguments": ["$event.clientX", "$event.clientY"], "events": ["dblclick", "contextmenu"], "requires": "raw-input 1, edit-preview 1, motion-events 1, activation-preview 1", "units": "logical client px"}`

Supported types are button, submit and reset. Form actions require an enclosing form. Provide a name through child text or an accessible label. Style the control explicitly.

Do not nest interactive controls. Use aria-label or aria-labelledby without a single text label.

Separate text from child elements using `<text>`.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

```vue
<button @click="save()">Save</button>
```

### switch

Attributes · `v-model` `aria-label` `accessible-label` `disabled` `:disabled` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

- defaults · `{"role": "switch"}`
- content · `{"elements": true, "mixed": false, "text": false}`
- requiredAttributes · `["v-model"]`
- layoutTag · `switch`
- attributeAliases · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Use a writable boolean model. The switch owns activation.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### select

Attributes · `name` `v-model` `required` `disabled` `:disabled` `aria-label` `aria-labelledby` `@change` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `autofocus` `className`

- defaults · `{"multiple": false, "role": "combobox"}`
- content · `{"elements": true, "mixed": false, "text": false}`
- layoutTag · `select`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Rust requires a writable string v-model and supports @change with the committed value. Provide static option children and a single string selection. Use a label or accessible name.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

```vue
<select v-model="kind" aria-label="Format"><option value="txt">Plain</option></select>
```

### option

Attributes · `value` `selected` `disabled` `class` `id`

- defaults · `{"disabled": false, "role": "option"}`
- content · `{"elements": false, "mixed": false, "text": true}`
- layoutTag · `option`

Only static text inside select. Set selected only for uncontrolled selection.

### progress

Attributes · `value` `:value` `max` `:max` `aria-label` `aria-labelledby` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

- defaults · `{"max": 1, "role": "progressbar"}`
- content · `{"elements": false, "mixed": false, "text": false}`
- layoutTag · `progress`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Omit value for indeterminate progress. Supply an accessible name.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

```vue
<progress aria-label="Download" value="3" max="10"/>
```

### fieldset

Attributes · `@click` `@keydown` `@keyup` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static", "role": "group"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Group only. Use aria-label or aria-labelledby. No implicit legend association or disabled propagation.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### legend

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block content only. No native legend border, form calculation or live region.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### output

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block content only. No native legend border, form calculation or live region.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### details

Attributes · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className` `open`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- layoutTag · `div`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Requires a leading summary and explicit body elements. Literal open only. No name groups or repeated rows.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

```vue
<details open><summary>More</summary><div>Content</div></details>
```

### summary

Attributes · `type` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `aria-labelledby` `aria-describedby` `aria-pressed` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `popovertarget` `popovertargetaction` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

- defaults · `{"alignItems": "center", "disabled": false, "display": "flex", "flexDirection": "row", "justifyContent": "center", "role": "button", "type": "submit"}`
- content · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- activation · `["click", "Enter", "Space"]`
- layoutTag · `button`
- attributeAliases · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

First child of details. Activation and expanded state are managed by the disclosure. No automatic marker.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

## Overlays and graphics

### dialog

Attributes · `v-model` `width` `height` `popover` `gap` `autofocus` `placement` `tab-order` `trap-focus` `cross-offset` `pixel-snap` `restore-focus` `tab-origin` `@close` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

- content · `{"elements": true, "mixed": false, "text": false}`
- requiredAttributes · `["v-model", "width", "height"]`
- layoutTag · `dialog`
- attributeAliases · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

Use a boolean model and pixel dimensions or 100% on both axes for a viewport modal. Anchored overlays also accept auto dimensions and 100% width. Use below-start to follow the anchor direction, below-left or below-right for a physical edge, and left-start or right-start for top-aligned side placement. Placement may flip at the viewport edge. A comma-separated list of physical candidates uses the supplied order, best fit and cross-axis shifting. Use left or right with start, center or end, and above or below with left, center or right. Read selectedOverlayCandidate() after layout. The above-start placement and signed cross-offset in px require renderer support. Use tab-order=anchor only with popover=manual. Literal restore-focus=false requires a viewport modal and modal-restore-focus plus tab-origin. Literal tab-origin=end requires tab-origin-end and a viewport modal or trapped manual popover.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### img

Attributes · `src` `:src` `alt` `:alt` `width` `height` `@load` `@error` `@abort` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

- defaults · `{"objectFit": "fill", "objectPosition": "50% 50%"}`
- content · `{"elements": false, "mixed": false, "text": false}`
- requiredAttributes · `["src"]`
- layoutTag · `img`
- attributeAliases · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

The default loader resolves local assets. Enable network-images for HTTP/HTTPS or register an ImageLoader. Custom loaders have priority.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### svg

Attributes · `viewBox` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

- content · `{"elements": true, "mixed": false, "text": false}`
- requiredAttributes · `["viewBox"]`
- layoutTag · `svg`
- attributeAliases · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

Provide one path with fill=currentColor. viewBox and d accept literals or bound geometry strings.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### canvas

Attributes · `:source` `id` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

- content · `{"elements": false, "mixed": false, "text": false}`
- sourceType · `CanvasSource`
- layoutTag · `canvas`
- attributeAliases · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

Use a Rust :source or a id for script batches. Set the viewport size in CSS. Shape child elements are unsupported.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### drawing

Attributes · `:source` `id` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

- content · `{"elements": false, "mixed": false, "text": false}`
- events · `["dblclick"]`
- sourceType · `DrawingSource`
- layoutTag · `drawing`
- attributeAliases · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

Use a Rust :source or a id for script batches. Set the viewport size in CSS. Shape child elements are unsupported.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### surface

Attributes · `:source` `width` `height` `:width` `:height` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

- defaults · `{"objectFit": "fill", "objectPosition": "50% 50%"}`
- content · `{"elements": false, "mixed": false, "text": false}`
- requiredAttributes · `[":source"]`
- layoutTag · `surface`
- attributeAliases · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

Bind a Rust SurfaceSource. Bitmap accepts packed RGBA8 and supports UI composition. Native child windows require Windows desktop and cannot composite opacity, transforms or rounded clipping. Paired dimensions override intrinsic size. D3D11 texture import requires a compatible Windows ANGLE host with --renderer gles --texture-d3d11. Offline texture trees report geometry only. No Canvas JS context.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.
