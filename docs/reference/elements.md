# Element reference

[简体中文](elements.zh-CN.md) · [Docs](../README.md) · [JSON](capabilities.json)

Generated from `ruvue inspect`. Content flags describe the grammar. See each restriction before combining children. The CLI examples are fragments.

Window and layout · [window](#window) [div](#div) [section](#section) [article](#article) [header](#header) [footer](#footer) [main](#main) [aside](#aside)

Text and navigation · [nav](#nav) [a](#a) [text](#text) [span](#span) [strong](#strong) [b](#b) [p](#p) [br](#br) [hr](#hr) [h1](#h1) [h2](#h2) [h3](#h3) [h4](#h4) [h5](#h5) [h6](#h6)

Forms and state · [form](#form) [label](#label) [input](#input) [textarea](#textarea) [button](#button) [switch](#switch) [select](#select) [option](#option) [progress](#progress)

Overlays and graphics · [dialog](#dialog) [img](#img) [svg](#svg) [canvas](#canvas) [drawing](#drawing) [surface](#surface)

## Window and layout

### window

Attributes · `title` `width` `height` `tab-boundary` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "flex", "flexDirection": "column", "tab-boundary": "exit"}`
- content · `{"elements": true, "mixed": false, "text": false}`

Use one application root. Set window dimensions in integer pixels.

### div

Attributes · `@layout` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-controls` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use display: flex for flex layout. Inline content supports text, span and br.

Use separate text nodes when combining text with child elements.

```vue
<div><div>First</div><div>Second</div></div>
```

### section

Attributes · `@layout` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-controls` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Block layout and type selector only. No implicit landmark role.

### article

Attributes · `@layout` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-controls` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Block layout and type selector only. No implicit landmark role.

### header

Attributes · `@layout` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-controls` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Block layout and type selector only. No implicit landmark role.

### footer

Attributes · `@layout` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-controls` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Block layout and type selector only. No implicit landmark role.

### main

Attributes · `@layout` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-controls` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Block layout and type selector only. No implicit landmark role.

### aside

Attributes · `@layout` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-controls` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "block", "position": "static"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Block layout and type selector only. No implicit landmark role.

## Text and navigation

### nav

Attributes · `@layout` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-controls` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "block", "position": "static", "role": "navigation"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use display: flex for flex layout. Inline content supports text, span and br.

Use separate text nodes when combining text with child elements.

### a

Attributes · `href` `@click` `aria-label` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"role": "link"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`
- requiredAttributes · `["href"]`
- activation · `["click", "Enter"]`

Standalone anchor with literal href. Handle navigation explicitly in the application.

```vue
<a href="help" @click="openHelp">Help</a>
```

### text

Attributes · `text` `:text` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- content · `{"elements": false, "mixed": false, "text": true}`

Provide one text value through content or the text attribute.

### span

Attributes · `class`

- defaults · `{"display": "inline"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Text run in a paragraph. Style with a static class. No independent layout box.

### strong

Attributes · `class`

- defaults · `{"display": "inline", "fontWeight": 700}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Text run in a paragraph. Style with a static class. No independent layout box.

### b

Attributes · `class`

- defaults · `{"display": "inline", "fontWeight": 700}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Text run in a paragraph. Style with a static class. No independent layout box.

### p

Attributes · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "block"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use text, static span classes and br for inline content.

### br

Attributes · —

- content · `{"elements": false, "mixed": false, "text": false}`

Empty line break within text.

### hr

Attributes · `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "block", "role": "separator"}`
- content · `{"elements": false, "mixed": false, "text": false}`

Empty separator.

### h1

Attributes · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "block", "level": 1, "role": "heading"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use text, static span classes and br for inline content.

### h2

Attributes · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "block", "level": 2, "role": "heading"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use text, static span classes and br for inline content.

### h3

Attributes · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "block", "level": 3, "role": "heading"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use text, static span classes and br for inline content.

### h4

Attributes · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "block", "level": 4, "role": "heading"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use text, static span classes and br for inline content.

### h5

Attributes · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "block", "level": 5, "role": "heading"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use text, static span classes and br for inline content.

### h6

Attributes · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "block", "level": 6, "role": "heading"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use text, static span classes and br for inline content.

## Forms and state

### form

Attributes · `aria-label` `aria-labelledby` `@submit` `@submit.prevent` `@reset` `@reset.prevent` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"display": "block", "role": "form"}`
- content · `{"elements": true, "mixed": false, "text": false}`

Local actions only. Use a named submit handler. Nested forms and network submission are unavailable.

```vue
<form aria-label="Search" @submit.prevent="search"><button>Search</button></form>
```

### label

Attributes · `for` `aria-label` `accessible-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`
- requiredAttributes · `["for"]`

Use for with a target id. Activation is delegated to that control.

Use separate text nodes when combining text with child elements.

```vue
<label for="query">Search</label>
```

### input

Attributes · `name` `v-model` `aria-label` `accessible-label` `required` `readonly` `disabled` `:disabled` `placeholder` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `@keydown` `@keyup` `type` `checked` `value` `@change` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"disabled": false, "multiline": false, "readonly": false, "required": false, "type": "text"}`
- content · `{"elements": false, "mixed": false, "text": false}`
- types · `["text", "password", "checkbox", "radio"]`
- models · `{"checkbox": "boolean", "password": "string", "radio": "string", "text": "string"}`

Editors accept a writable string model or a local initial value. Provide an accessible name through aria-label, aria-labelledby or an associated label.

Use text or password for single-line editors, checkbox for a boolean and radio for a string choice. Use textarea for multiple lines.

```vue
<input type="text" v-model="query" aria-label="Search" />
```

### textarea

Attributes · `name` `v-model` `aria-label` `accessible-label` `required` `readonly` `disabled` `:disabled` `placeholder` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `@keydown` `@keyup` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"disabled": false, "multiline": true, "readonly": false, "required": false, "resize": "both"}`
- content · `{"elements": false, "mixed": false, "text": true}`

Editors accept a writable string model or a local initial value. Provide an accessible name through aria-label, aria-labelledby or an associated label.

CSS resize accepts both, none, horizontal and vertical.

Omit type. Use plain initial text or a string v-model.

```vue
<textarea v-model="notes" aria-label="Notes" />
```

### button

Attributes · `type` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `aria-labelledby` `aria-describedby` `aria-pressed` `aria-expanded` `aria-controls` `aria-haspopup` `aria-disabled` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"alignItems": "center", "disabled": false, "display": "flex", "flexDirection": "row", "justifyContent": "center", "role": "button", "type": "submit"}`
- content · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`
- activation · `["click", "Enter", "Space"]`

Supported types are button, submit and reset. Form actions require an enclosing form. Provide a name through child text or an accessible label. Style the control explicitly.

Do not nest interactive controls. Use aria-label or aria-labelledby without a single text label.

Separate text from child elements using `<text>`.

```vue
<button @click="save">Save</button>
```

### switch

Attributes · `v-model` `aria-label` `accessible-label` `disabled` `:disabled` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"role": "switch"}`
- content · `{"elements": true, "mixed": false, "text": false}`
- requiredAttributes · `["v-model"]`

Use a writable boolean model. The switch owns activation.

### select

Attributes · `name` `v-model` `required` `disabled` `:disabled` `aria-label` `aria-labelledby` `@change` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"multiple": false, "role": "combobox"}`
- content · `{"elements": true, "mixed": false, "text": false}`

Rust requires a writable string v-model and supports @change with the committed value. Provide static option children and a single string selection. Use a label or accessible name.

```vue
<select v-model="kind" aria-label="Format"><option value="txt">Plain</option></select>
```

### option

Attributes · `value` `selected` `disabled` `class` `id`

- defaults · `{"disabled": false, "role": "option"}`
- content · `{"elements": false, "mixed": false, "text": true}`

Only static text inside select. Set selected only for uncontrolled selection.

### progress

Attributes · `value` `:value` `max` `:max` `aria-label` `aria-labelledby` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"max": 1, "role": "progressbar"}`
- content · `{"elements": false, "mixed": false, "text": false}`

Omit value for indeterminate progress. Supply an accessible name.

```vue
<progress aria-label="Download" value="3" max="10"/>
```

## Overlays and graphics

### dialog

Attributes · `v-model` `width` `height` `popover` `gap` `autofocus` `placement` `@close` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- content · `{"elements": true, "mixed": false, "text": false}`
- requiredAttributes · `["v-model", "width", "height"]`

Use a boolean model and pixel dimensions or 100% on both axes for a viewport modal. Anchored overlays also accept auto dimensions and 100% width.

### img

Attributes · `src` `:src` `alt` `:alt` `width` `height` `@load` `@error` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"objectFit": "fill", "objectPosition": "50% 50%"}`
- content · `{"elements": false, "mixed": false, "text": false}`
- requiredAttributes · `["src"]`

The default loader resolves local assets. Enable network-images for HTTP/HTTPS or register an ImageLoader. Custom loaders have priority.

### svg

Attributes · `viewBox` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- content · `{"elements": true, "mixed": false, "text": false}`
- requiredAttributes · `["viewBox"]`

Provide exactly one static path with d and fill=currentColor.

### canvas

Attributes · `:source` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- content · `{"elements": false, "mixed": false, "text": false}`
- requiredAttributes · `[":source"]`
- sourceType · `CanvasSource`

Bind a Rust graphics field and size the viewport with CSS. Shape child elements are unsupported.

### drawing

Attributes · `:source` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- content · `{"elements": false, "mixed": false, "text": false}`
- events · `["dblclick"]`
- requiredAttributes · `[":source"]`
- sourceType · `DrawingSource`

Bind a Rust graphics field and size the viewport with CSS. Shape child elements are unsupported.

### surface

Attributes · `:source` `width` `height` `:width` `:height` `@layout` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

- defaults · `{"objectFit": "fill", "objectPosition": "50% 50%"}`
- content · `{"elements": false, "mixed": false, "text": false}`
- requiredAttributes · `[":source"]`

Bind a Rust SurfaceSource. Bitmap accepts packed RGBA8 and supports UI composition. Native child windows require Windows desktop and cannot composite opacity, transforms or rounded clipping. Paired dimensions override intrinsic size. D3D11 texture import requires a compatible Windows ANGLE host with --renderer gles --texture-d3d11. Offline texture trees report geometry only. No Canvas JS context.
