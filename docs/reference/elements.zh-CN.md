# 标签参考

[English](elements.md) · [文档](../README.zh-CN.md) · [JSON](capabilities.json)

由 `ruvue inspect` 生成。内容标志描述语法入口，组合子节点还须遵循各项限制。示例为片段，英文限制原文与 CLI 一致。

窗口与布局 · [window](#window) [div](#div) [section](#section) [article](#article) [header](#header) [footer](#footer) [main](#main) [aside](#aside)

文字与导航 · [nav](#nav) [a](#a) [text](#text) [span](#span) [strong](#strong) [b](#b) [p](#p) [br](#br) [hr](#hr) [h1](#h1) [h2](#h2) [h3](#h3) [h4](#h4) [h5](#h5) [h6](#h6)

表单与状态 · [form](#form) [label](#label) [input](#input) [textarea](#textarea) [button](#button) [switch](#switch) [select](#select) [option](#option) [progress](#progress)

浮层与图形 · [dialog](#dialog) [img](#img) [svg](#svg) [canvas](#canvas) [drawing](#drawing) [surface](#surface)

## 窗口与布局

### window

属性 · `title` `width` `height` `tab-boundary` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

单个根窗口，宽高使用整数像素。

- 默认值 · `{"display": "flex", "flexDirection": "column", "tab-boundary": "exit"}`
- 内容 · `{"elements": true, "mixed": false, "text": false}`

Use one application root. Set window dimensions in integer pixels.

### div

属性 · `@layout` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-controls` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

默认块布局。弹性布局需声明 display:flex，控件旁的独立文字用 text。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use display: flex for flex layout. Inline content supports text, span and br.

Use separate text nodes when combining text with child elements.

```vue
<div><div>First</div><div>Second</div></div>
```

### section

属性 · `@layout` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-controls` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Block layout and type selector only. No implicit landmark role.

### article

属性 · `@layout` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-controls` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Block layout and type selector only. No implicit landmark role.

### header

属性 · `@layout` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-controls` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Block layout and type selector only. No implicit landmark role.

### footer

属性 · `@layout` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-controls` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Block layout and type selector only. No implicit landmark role.

### main

属性 · `@layout` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-controls` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Block layout and type selector only. No implicit landmark role.

### aside

属性 · `@layout` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-controls` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Block layout and type selector only. No implicit landmark role.

## 文字与导航

### nav

属性 · `@layout` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-controls` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

默认 Navigation，禁止重复指定角色和直接激活。

- 默认值 · `{"display": "block", "position": "static", "role": "navigation"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use display: flex for flex layout. Inline content supports text, span and br.

Use separate text nodes when combining text with child elements.

### a

属性 · `href` `@click` `aria-label` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

href 使用静态值，应用负责导航。

- 默认值 · `{"role": "link"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`
- 必需属性 · `["href"]`
- 激活 · `["click", "Enter"]`

Standalone anchor with literal href. Handle navigation explicitly in the application.

```vue
<a href="help" @click="openHelp">Help</a>
```

### text

属性 · `text` `:text` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

内容或 text 属性提供一个文字值。

- 内容 · `{"elements": false, "mixed": false, "text": true}`

Provide one text value through content or the text attribute.

### span

属性 · `class`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Text run in a paragraph. Style with a static class. No independent layout box.

### strong

属性 · `class`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline", "fontWeight": 700}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Text run in a paragraph. Style with a static class. No independent layout box.

### b

属性 · `class`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline", "fontWeight": 700}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Text run in a paragraph. Style with a static class. No independent layout box.

### p

属性 · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

支持文本、嵌套行内强调与 br。

- 默认值 · `{"display": "block"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use text, static span classes and br for inline content.

### br

属性 · —

空节点，在行内换行。

- 内容 · `{"elements": false, "mixed": false, "text": false}`

Empty line break within text.

### hr

属性 · `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

空节点，表示分隔线。

- 默认值 · `{"display": "block", "role": "separator"}`
- 内容 · `{"elements": false, "mixed": false, "text": false}`

Empty separator.

### h1

属性 · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

支持文本、嵌套行内强调与 br。

- 默认值 · `{"display": "block", "level": 1, "role": "heading"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use text, static span classes and br for inline content.

### h2

属性 · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

支持文本、嵌套行内强调与 br。

- 默认值 · `{"display": "block", "level": 2, "role": "heading"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use text, static span classes and br for inline content.

### h3

属性 · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

支持文本、嵌套行内强调与 br。

- 默认值 · `{"display": "block", "level": 3, "role": "heading"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use text, static span classes and br for inline content.

### h4

属性 · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

支持文本、嵌套行内强调与 br。

- 默认值 · `{"display": "block", "level": 4, "role": "heading"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use text, static span classes and br for inline content.

### h5

属性 · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

支持文本、嵌套行内强调与 br。

- 默认值 · `{"display": "block", "level": 5, "role": "heading"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use text, static span classes and br for inline content.

### h6

属性 · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

支持文本、嵌套行内强调与 br。

- 默认值 · `{"display": "block", "level": 6, "role": "heading"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`

Use text, static span classes and br for inline content.

## 表单与状态

### form

属性 · `aria-label` `aria-labelledby` `@submit` `@submit.prevent` `@reset` `@reset.prevent` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

命名处理器处理本地提交，不支持嵌套或网络提交。

- 默认值 · `{"display": "block", "role": "form"}`
- 内容 · `{"elements": true, "mixed": false, "text": false}`

Local actions only. Use a named submit handler. Nested forms and network submission are unavailable.

```vue
<form aria-label="Search" @submit.prevent="search"><button>Search</button></form>
```

### label

属性 · `for` `aria-label` `accessible-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

用 for 指向控件 id，检查点击后焦点。

- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`
- 必需属性 · `["for"]`

Use for with a target id. Activation is delegated to that control.

Use separate text nodes when combining text with child elements.

```vue
<label for="query">Search</label>
```

### input

属性 · `name` `v-model` `aria-label` `accessible-label` `required` `readonly` `disabled` `:disabled` `placeholder` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `@keydown` `@keyup` `type` `checked` `value` `@change` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

按类型选择模型。使用关联标签或无障碍名称。

- 默认值 · `{"disabled": false, "multiline": false, "readonly": false, "required": false, "type": "text"}`
- 内容 · `{"elements": false, "mixed": false, "text": false}`
- 类型 · `["text", "password", "checkbox", "radio"]`
- 模型 · `{"checkbox": "boolean", "password": "string", "radio": "string", "text": "string"}`

Editors accept a writable string model or a local initial value. Provide an accessible name through aria-label, aria-labelledby or an associated label.

Use text or password for single-line editors, checkbox for a boolean and radio for a string choice. Use textarea for multiple lines.

```vue
<input type="text" v-model="query" aria-label="Search" />
```

### textarea

属性 · `name` `v-model` `aria-label` `accessible-label` `required` `readonly` `disabled` `:disabled` `placeholder` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `@keydown` `@keyup` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

不指定 type，使用纯文本初值或可写字符串，提供无障碍名称。

- 默认值 · `{"disabled": false, "multiline": true, "readonly": false, "required": false, "resize": "both"}`
- 内容 · `{"elements": false, "mixed": false, "text": true}`

Editors accept a writable string model or a local initial value. Provide an accessible name through aria-label, aria-labelledby or an associated label.

CSS resize accepts both, none, horizontal and vertical.

Omit type. Use plain initial text or a string v-model.

```vue
<textarea v-model="notes" aria-label="Notes" />
```

### button

属性 · `type` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `aria-labelledby` `aria-describedby` `aria-pressed` `aria-expanded` `aria-controls` `aria-haspopup` `aria-disabled` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

用内容或无障碍标签提供名称。禁止嵌套交互控件。提交、重置按钮需在表单内。

- 默认值 · `{"alignItems": "center", "disabled": false, "display": "flex", "flexDirection": "row", "justifyContent": "center", "role": "button", "type": "submit"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "strong", "b", "br"], "mixed": true, "text": true}`
- 激活 · `["click", "Enter", "Space"]`

Supported types are button, submit and reset. Form actions require an enclosing form. Provide a name through child text or an accessible label. Style the control explicitly.

Do not nest interactive controls. Use aria-label or aria-labelledby without a single text label.

Separate text from child elements using `<text>`.

```vue
<button @click="save">Save</button>
```

### switch

属性 · `v-model` `aria-label` `accessible-label` `disabled` `:disabled` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

绑定可写布尔模型，由开关处理激活。

- 默认值 · `{"role": "switch"}`
- 内容 · `{"elements": true, "mixed": false, "text": false}`
- 必需属性 · `["v-model"]`

Use a writable boolean model. The switch owns activation.

### select

属性 · `name` `v-model` `required` `disabled` `:disabled` `aria-label` `aria-labelledby` `@change` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

Rust 需要可写字符串模型。仅静态单选，change 可接收提交值。

- 默认值 · `{"multiple": false, "role": "combobox"}`
- 内容 · `{"elements": true, "mixed": false, "text": false}`

Rust requires a writable string v-model and supports @change with the committed value. Provide static option children and a single string selection. Use a label or accessible name.

```vue
<select v-model="kind" aria-label="Format"><option value="txt">Plain</option></select>
```

### option

属性 · `value` `selected` `disabled` `class` `id`

只在 select 内使用静态文字。受控值由模型决定。

- 默认值 · `{"disabled": false, "role": "option"}`
- 内容 · `{"elements": false, "mixed": false, "text": true}`

Only static text inside select. Set selected only for uncontrolled selection.

### progress

属性 · `value` `:value` `max` `:max` `aria-label` `aria-labelledby` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

提供名称。省略 value 表示进度未知。

- 默认值 · `{"max": 1, "role": "progressbar"}`
- 内容 · `{"elements": false, "mixed": false, "text": false}`

Omit value for indeterminate progress. Supply an accessible name.

```vue
<progress aria-label="Download" value="3" max="10"/>
```

## 浮层与图形

### dialog

属性 · `v-model` `width` `height` `popover` `gap` `autofocus` `placement` `@close` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

布尔模型。全屏模态宽高均设 100%，锚定弹层可使用自动尺寸。

- 内容 · `{"elements": true, "mixed": false, "text": false}`
- 必需属性 · `["v-model", "width", "height"]`

Use a boolean model and pixel dimensions or 100% on both axes for a viewport modal. Anchored overlays also accept auto dimensions and 100% width.

### img

属性 · `src` `:src` `alt` `:alt` `width` `height` `@load` `@error` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

提供替代文本。网络图片须显式启用。

- 默认值 · `{"objectFit": "fill", "objectPosition": "50% 50%"}`
- 内容 · `{"elements": false, "mixed": false, "text": false}`
- 必需属性 · `["src"]`

The default loader resolves local assets. Enable network-images for HTTP/HTTPS or register an ImageLoader. Custom loaders have priority.

### svg

属性 · `viewBox` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

仅单条静态 path，使用 d 和 fill=currentColor。

- 内容 · `{"elements": true, "mixed": false, "text": false}`
- 必需属性 · `["viewBox"]`

Provide exactly one static path with d and fill=currentColor.

### canvas

属性 · `:source` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

绑定 Rust 图形字段，用 CSS 设置视口，暂不支持图形子标签。

- 内容 · `{"elements": false, "mixed": false, "text": false}`
- 必需属性 · `[":source"]`
- 来源 · `CanvasSource`

Bind a Rust graphics field and size the viewport with CSS. Shape child elements are unsupported.

### drawing

属性 · `:source` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

绑定 Rust 图形字段，用 CSS 设置视口，暂不支持图形子标签。

- 内容 · `{"elements": false, "mixed": false, "text": false}`
- 事件 · `["dblclick"]`
- 必需属性 · `[":source"]`
- 来源 · `DrawingSource`

Bind a Rust graphics field and size the viewport with CSS. Shape child elements are unsupported.

### surface

属性 · `:source` `width` `height` `:width` `:height` `@layout` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show`

外部帧。纹理需兼容的 Windows ANGLE 宿主，离线只验证几何。

- 默认值 · `{"objectFit": "fill", "objectPosition": "50% 50%"}`
- 内容 · `{"elements": false, "mixed": false, "text": false}`
- 必需属性 · `[":source"]`

Bind a Rust SurfaceSource. Bitmap accepts packed RGBA8 and supports UI composition. Native child windows require Windows desktop and cannot composite opacity, transforms or rounded clipping. Paired dimensions override intrinsic size. D3D11 texture import requires a compatible Windows ANGLE host with --renderer gles --texture-d3d11. Offline texture trees report geometry only. No Canvas JS context.
