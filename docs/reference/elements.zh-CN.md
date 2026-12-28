# 标签参考

[English](elements.md) · [文档](../README.zh-CN.md) · [JSON](capabilities.json)

由 `ruvue inspect` 生成。内容标志描述语法入口，组合子节点还须遵循各项限制。示例为片段，英文限制原文与 CLI 一致。

窗口与布局 · [window](#window) [div](#div) [section](#section) [article](#article) [header](#header) [footer](#footer) [main](#main) [aside](#aside) [figure](#figure) [figcaption](#figcaption) [blockquote](#blockquote) [address](#address) [hgroup](#hgroup) [dl](#dl) [dt](#dt) [dd](#dd) [search](#search) [ul](#ul) [ol](#ol) [li](#li)

文字与导航 · [nav](#nav) [a](#a) [text](#text) [span](#span) [strong](#strong) [b](#b) [em](#em) [i](#i) [u](#u) [ins](#ins) [small](#small) [mark](#mark) [code](#code) [kbd](#kbd) [samp](#samp) [var](#var) [cite](#cite) [abbr](#abbr) [time](#time) [data](#data) [dfn](#dfn) [p](#p) [br](#br) [hr](#hr) [h1](#h1) [h2](#h2) [h3](#h3) [h4](#h4) [h5](#h5) [h6](#h6)

表格 · [table](#table) [thead](#thead) [tbody](#tbody) [tr](#tr) [th](#th) [td](#td)

表单与状态 · [form](#form) [label](#label) [input](#input) [textarea](#textarea) [button](#button) [switch](#switch) [select](#select) [option](#option) [progress](#progress) [fieldset](#fieldset) [legend](#legend) [output](#output) [details](#details) [summary](#summary)

浮层与图形 · [dialog](#dialog) [img](#img) [svg](#svg) [canvas](#canvas) [drawing](#drawing) [surface](#surface)

## 窗口与布局

### window

属性 · `title` `width` `height` `tab-boundary` `@resize` `@fullscreenchange` `@fullscreenerror` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `aria-hidden` `aria-busy` `aria-description` `:data-*` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

单个根窗口，宽高使用整数像素。

- 默认值 · `{"display": "flex", "flexDirection": "column", "tab-boundary": "exit"}`
- 内容 · `{"elements": true, "mixed": false, "text": false}`
- 布局分类 · `window`
- 属性别名 · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

Use one application root. Set window dimensions in integer pixels.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### div

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `aria-level` `className` `@dblclick` `@contextmenu` `@scroll` `@scrollend` `scrollbars` `windowing` `aria-sort` `:aria-sort`

默认块布局。弹性布局需声明 display:flex，控件旁的独立文字用 text。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "ariaSort": "aria-sort", "className": "class"}`
- 标题级别 · `[1, 2, 3, 4, 5, 6]`
- 指针手势 · `{"arguments": ["$event.clientX", "$event.clientY"], "events": ["dblclick", "contextmenu"], "requires": "raw-input 1, edit-preview 1, motion-events 1, activation-preview 1", "units": "logical client px"}`
- 滚动条 · `{"default": "none", "dynamic": false, "values": ["none", "auto"]}`
- 窗口化 · `{"default": "none", "dynamic": false, "limit": "one vertical viewport with a direct keyed fixed-height repeat", "values": ["none", "fixed"]}`

Use display: flex for flex layout. Inline content supports text, span and br.

Use separate text nodes when combining text with child elements.

A noninteractive role=heading defaults to level 2. Literal aria-level accepts 1 through 6.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

```vue
<div><div>First</div><div>Second</div></div>
```

### section

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### article

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### header

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### footer

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### main

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### aside

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### figure

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### figcaption

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### blockquote

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `cite` `className`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### address

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "fontStyle": "italic", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Use display: flex for flex layout. Inline content supports text, span and br.

Use separate text nodes when combining text with child elements.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### hgroup

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### dl

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### dt

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### dd

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### search

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

提供块布局和类型选择器，无隐式地标角色。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block layout and type selector only. No implicit landmark role.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### ul

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

复用列表或列表项角色，暂不生成项目符号和编号。

- 默认值 · `{"display": "block", "position": "static", "role": "list"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

List and listitem accessibility roles. No automatic bullets, counters or numbering.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### ol

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

复用列表或列表项角色，暂不生成项目符号和编号。

- 默认值 · `{"display": "block", "position": "static", "role": "list"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

List and listitem accessibility roles. No automatic bullets, counters or numbering.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### li

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

复用列表或列表项角色，暂不生成项目符号和编号。

- 默认值 · `{"display": "block", "position": "static", "role": "listitem"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

List and listitem accessibility roles. No automatic bullets, counters or numbering.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

## 文字与导航

### nav

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

默认 Navigation，禁止重复指定角色和直接激活。

- 默认值 · `{"display": "block", "position": "static", "role": "navigation"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Use display: flex for flex layout. Inline content supports text, span and br.

Use separate text nodes when combining text with child elements.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### a

属性 · `href` `@click` `aria-label` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

href 使用静态值，应用负责导航。

- 默认值 · `{"role": "link"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 必需属性 · `["href"]`
- 激活 · `["click", "Enter"]`
- 布局分类 · `a`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Standalone anchor with literal or bound href. An optional Rust getter may omit the address. Handle navigation explicitly in the application.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

```vue
<a href="help" @click="openHelp()">Help</a>
```

### text

属性 · `text` `:text` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

内容或 text 属性提供一个文字值。

- 内容 · `{"elements": false, "mixed": false, "text": true}`
- 布局分类 · `text`
- 属性别名 · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

Provide one text value through content or the text attribute.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### span

属性 · `class` `data-*` `title` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### strong

属性 · `class` `data-*` `title` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline", "fontWeight": 700}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### b

属性 · `class` `data-*` `title` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline", "fontWeight": 700}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### em

属性 · `class` `data-*` `title` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline", "fontStyle": "italic"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### i

属性 · `class` `data-*` `title` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline", "fontStyle": "italic"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### u

属性 · `class` `data-*` `title` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline", "textDecoration": "underline"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### ins

属性 · `class` `data-*` `title` `datetime` `cite` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline", "textDecoration": "underline"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### small

属性 · `class` `data-*` `title` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline", "fontSize": "83.3333%"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### mark

属性 · `class` `data-*` `title` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Inline text run. No independent highlight background or per-run font family.

### code

属性 · `class` `data-*` `title` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Inline text run. No independent highlight background or per-run font family.

### kbd

属性 · `class` `data-*` `title` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Inline text run. No independent highlight background or per-run font family.

### samp

属性 · `class` `data-*` `title` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Inline text run. No independent highlight background or per-run font family.

### var

属性 · `class` `data-*` `title` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline", "fontStyle": "italic"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### cite

属性 · `class` `data-*` `title` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline", "fontStyle": "italic"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### abbr

属性 · `class` `data-*` `title` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### time

属性 · `class` `data-*` `title` `datetime` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### data

属性 · `class` `data-*` `title` `value` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### dfn

属性 · `class` `data-*` `title` `className`

行内文字使用静态类，混排时没有独立布局盒。

- 默认值 · `{"display": "inline", "fontStyle": "italic"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `span`

Text run in a paragraph. Style with a static class. No independent layout box.

### p

属性 · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

支持文本、嵌套行内强调与 br。

- 默认值 · `{"display": "block"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `p`
- 属性别名 · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Use text, static span classes and br for inline content.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### br

属性 · —

空节点，在行内换行。

- 内容 · `{"elements": false, "mixed": false, "text": false}`
- 布局分类 · `br`

Empty line break within text.

### hr

属性 · `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

空节点，表示分隔线。

- 默认值 · `{"display": "block", "role": "separator"}`
- 内容 · `{"elements": false, "mixed": false, "text": false}`
- 布局分类 · `hr`
- 属性别名 · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

Empty separator.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### h1

属性 · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `draggable` `:draggable` `aria-level` `className`

支持文本、嵌套行内强调与 br。

- 默认值 · `{"display": "block", "level": 1, "role": "heading"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `h1`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`
- 标题级别 · `[1, 2, 3, 4, 5, 6]`

Use text, static span classes and br for inline content.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### h2

属性 · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `draggable` `:draggable` `aria-level` `className`

支持文本、嵌套行内强调与 br。

- 默认值 · `{"display": "block", "level": 2, "role": "heading"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `h2`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`
- 标题级别 · `[1, 2, 3, 4, 5, 6]`

Use text, static span classes and br for inline content.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### h3

属性 · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `draggable` `:draggable` `aria-level` `className`

支持文本、嵌套行内强调与 br。

- 默认值 · `{"display": "block", "level": 3, "role": "heading"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `h3`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`
- 标题级别 · `[1, 2, 3, 4, 5, 6]`

Use text, static span classes and br for inline content.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### h4

属性 · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `draggable` `:draggable` `aria-level` `className`

支持文本、嵌套行内强调与 br。

- 默认值 · `{"display": "block", "level": 4, "role": "heading"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `h4`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`
- 标题级别 · `[1, 2, 3, 4, 5, 6]`

Use text, static span classes and br for inline content.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### h5

属性 · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `draggable` `:draggable` `aria-level` `className`

支持文本、嵌套行内强调与 br。

- 默认值 · `{"display": "block", "level": 5, "role": "heading"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `h5`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`
- 标题级别 · `[1, 2, 3, 4, 5, 6]`

Use text, static span classes and br for inline content.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### h6

属性 · `aria-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `draggable` `:draggable` `aria-level` `className`

支持文本、嵌套行内强调与 br。

- 默认值 · `{"display": "block", "level": 6, "role": "heading"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `h6`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`
- 标题级别 · `[1, 2, 3, 4, 5, 6]`

Use text, static span classes and br for inline content.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

## 表格

### table

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

需 fixed-table=1、显式宽度、table-layout: fixed 和 border-collapse: collapse。列宽等分，暂不按内容分配列宽。

- 默认值 · `{"display": "block", "position": "static", "role": "table"}`
- 内容 · `{"elements": true, "mixed": false, "text": false}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Requires fixed-table=1, a non-auto width, table-layout: fixed and border-collapse: collapse.

Use thead or tbody around rows. Equal columns, middle alignment and solid row bottom separators only.

Use scope=col or scope=row on th. No automatic column measurement, spanning cells or general border conflict resolution.

```vue
<table style="width:100%;table-layout:fixed;border-collapse:collapse" aria-label="Files"><thead><tr><th scope="col">Name</th></tr></thead><tbody><tr><td>Notes</td></tr></tbody></table>
```

### thead

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

表头行组，直接容纳 tr。保留布局容器，无独立行组角色。

- 默认值 · `{"display": "block", "position": "static", "role": null}`
- 内容 · `{"elements": true, "mixed": false, "text": false}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Requires fixed-table=1, a non-auto width, table-layout: fixed and border-collapse: collapse.

Use thead or tbody around rows. Equal columns, middle alignment and solid row bottom separators only.

Use scope=col or scope=row on th. No automatic column measurement, spanning cells or general border conflict resolution.

### tbody

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

数据行组，直接容纳 tr。保留布局容器，无独立行组角色。

- 默认值 · `{"display": "block", "position": "static", "role": null}`
- 内容 · `{"elements": true, "mixed": false, "text": false}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Requires fixed-table=1, a non-auto width, table-layout: fixed and border-collapse: collapse.

Use thead or tbody around rows. Equal columns, middle alignment and solid row bottom separators only.

Use scope=col or scope=row on th. No automatic column measurement, spanning cells or general border conflict resolution.

### tr

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

按挂载顺序登记行索引。仅支持折叠行底实线，不支持通用边框冲突解析。

- 默认值 · `{"display": "block", "position": "static", "role": "row"}`
- 内容 · `{"elements": true, "mixed": false, "text": false}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Requires fixed-table=1, a non-auto width, table-layout: fixed and border-collapse: collapse.

Use thead or tbody around rows. Equal columns, middle alignment and solid row bottom separators only.

Use scope=col or scope=row on th. No automatic column measurement, spanning cells or general border conflict resolution.

### th

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className` `scope` `aria-sort` `:aria-sort`

列头可写 scope=col，行头须写 scope=row。默认取后代文字为名称。使用 aria-sort 或 :aria-sort 标记排序方向，需 aria-sort=1。支持 none、ascending、descending、other。tree 与 inspect 的 ariaSort 保留显式 none，缺省返回 null。内含 button 时可在 th 上监听冒泡 click，排序和数据更新由应用执行。暂不支持跨行或跨列。

- 默认值 · `{"display": "block", "position": "static", "role": "columnheader"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "ariaSort": "aria-sort", "className": "class"}`

Requires fixed-table=1, a non-auto width, table-layout: fixed and border-collapse: collapse.

Use thead or tbody around rows. Equal columns, middle alignment and solid row bottom separators only.

Use scope=col or scope=row on th. No automatic column measurement, spanning cells or general border conflict resolution.

### td

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

单元格按行内顺序登记列索引，内容垂直居中。暂不支持跨行或跨列。

- 默认值 · `{"display": "block", "position": "static", "role": "cell"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Requires fixed-table=1, a non-auto width, table-layout: fixed and border-collapse: collapse.

Use thead or tbody around rows. Equal columns, middle alignment and solid row bottom separators only.

Use scope=col or scope=row on th. No automatic column measurement, spanning cells or general border conflict resolution.

## 表单与状态

### form

属性 · `aria-label` `aria-labelledby` `@submit` `@submit.prevent` `@reset` `@reset.prevent` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

命名处理器处理本地提交，不支持嵌套或网络提交。

- 默认值 · `{"display": "block", "role": "form"}`
- 内容 · `{"elements": true, "mixed": false, "text": false}`
- 布局分类 · `form`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Local actions only. Use a named submit handler. Nested forms and network submission are unavailable.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

```vue
<form aria-label="Search" @submit.prevent="search"><button>Search</button></form>
```

### label

属性 · `for` `aria-label` `accessible-label` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `htmlFor` `className`

用 for 指向控件 id，检查点击后焦点。

- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 必需属性 · `["for"]`
- 布局分类 · `label`
- 属性别名 · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class", "htmlFor": "for"}`

Use for with a target id. Activation is delegated to that control.

Use separate text nodes when combining text with child elements.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

```vue
<label for="query">Search</label>
```

### input

属性 · `name` `v-model` `aria-label` `accessible-label` `required` `readonly` `disabled` `:disabled` `placeholder` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `@keydown` `@keyup` `type` `checked` `value` `@change` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `@input` `:value` `draggable` `:draggable` `autofocus` `size` `indeterminate` `:indeterminate` `className`

按类型选择模型。使用关联标签或无障碍名称。

- 默认值 · `{"disabled": false, "multiline": false, "readonly": false, "required": false, "type": "text"}`
- 内容 · `{"elements": false, "mixed": false, "text": false}`
- 类型 · `["text", "password", "checkbox", "radio", "range", "search", "email", "url", "tel"]`
- 模型 · `{"checkbox": "boolean", "email": "string", "password": "string", "radio": "string", "search": "string", "tel": "string", "text": "string", "url": "string"}`
- 布局分类 · `input`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Editors accept a writable string model or a local initial value. Provide an accessible name through aria-label, aria-labelledby or an associated label.

Use text or password for single-line editors, checkbox for a boolean and radio for a string choice. Range supports min, max, step, value and input/change listeners. Use textarea for multiple lines.

Positive integer size on input and rows/cols on textarea set editor fallback dimensions. CSS sizes take priority.

Search, email, url and tel use the plain text editor. No validation or special keyboard. Indeterminate controls checkbox presentation independently of the boolean model.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

```vue
<input type="text" v-model="query" aria-label="Search" />
```

### textarea

属性 · `name` `v-model` `aria-label` `accessible-label` `required` `readonly` `disabled` `:disabled` `placeholder` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `@keydown` `@keyup` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `@input` `:value` `draggable` `:draggable` `autofocus` `rows` `cols` `className`

不指定 type，使用纯文本初值或可写字符串，提供无障碍名称。

- 默认值 · `{"disabled": false, "multiline": true, "readonly": false, "required": false, "resize": "both"}`
- 内容 · `{"elements": false, "mixed": false, "text": true}`
- 布局分类 · `textarea`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Editors accept a writable string model or a local initial value. Provide an accessible name through aria-label, aria-labelledby or an associated label.

CSS resize accepts both, none, horizontal and vertical.

Omit type. Use plain initial text or a string v-model.

Positive integer size on input and rows/cols on textarea set editor fallback dimensions. CSS sizes take priority.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

```vue
<textarea v-model="notes" aria-label="Notes" />
```

### button

属性 · `type` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `aria-labelledby` `aria-describedby` `aria-pressed` `aria-expanded` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `popovertarget` `popovertargetaction` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `autofocus` `className` `@dblclick` `@contextmenu`

用内容或无障碍标签提供名称。禁止嵌套交互控件。提交、重置按钮需在表单内。

- 默认值 · `{"alignItems": "center", "disabled": false, "display": "flex", "flexDirection": "row", "justifyContent": "center", "role": "button", "type": "submit"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 激活 · `["click", "Enter", "Space"]`
- 布局分类 · `button`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`
- 指针手势 · `{"arguments": ["$event.clientX", "$event.clientY"], "events": ["dblclick", "contextmenu"], "requires": "raw-input 1, edit-preview 1, motion-events 1, activation-preview 1", "units": "logical client px"}`

Supported types are button, submit and reset. Form actions require an enclosing form. Provide a name through child text or an accessible label. Style the control explicitly.

Do not nest interactive controls. Use aria-label or aria-labelledby without a single text label.

Separate text from child elements using `<text>`.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

```vue
<button @click="save()">Save</button>
```

### switch

属性 · `v-model` `aria-label` `accessible-label` `disabled` `:disabled` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

绑定可写布尔模型，由开关处理激活。

- 默认值 · `{"role": "switch"}`
- 内容 · `{"elements": true, "mixed": false, "text": false}`
- 必需属性 · `["v-model"]`
- 布局分类 · `switch`
- 属性别名 · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Use a writable boolean model. The switch owns activation.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### select

属性 · `name` `v-model` `required` `disabled` `:disabled` `aria-label` `aria-labelledby` `@change` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `autofocus` `className`

Rust 需要可写字符串模型。仅静态单选，change 可接收提交值。

- 默认值 · `{"multiple": false, "role": "combobox"}`
- 内容 · `{"elements": true, "mixed": false, "text": false}`
- 布局分类 · `select`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Rust requires a writable string v-model and supports @change with the committed value. Provide static option children and a single string selection. Use a label or accessible name.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

```vue
<select v-model="kind" aria-label="Format"><option value="txt">Plain</option></select>
```

### option

属性 · `value` `selected` `disabled` `class` `id`

只在 select 内使用静态文字。受控值由模型决定。

- 默认值 · `{"disabled": false, "role": "option"}`
- 内容 · `{"elements": false, "mixed": false, "text": true}`
- 布局分类 · `option`

Only static text inside select. Set selected only for uncontrolled selection.

### progress

属性 · `value` `:value` `max` `:max` `aria-label` `aria-labelledby` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

提供名称。省略 value 表示进度未知。

- 默认值 · `{"max": 1, "role": "progressbar"}`
- 内容 · `{"elements": false, "mixed": false, "text": false}`
- 布局分类 · `progress`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Omit value for indeterminate progress. Supply an accessible name.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

```vue
<progress aria-label="Download" value="3" max="10"/>
```

### fieldset

属性 · `@click` `@keydown` `@keyup` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

分组角色，名称需显式关联，无禁用传播。

- 默认值 · `{"display": "block", "position": "static", "role": "group"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Group only. Use aria-label or aria-labelledby. No implicit legend association or disabled propagation.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### legend

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

普通块，不自动关联分组。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block content only. No native legend border, form calculation or live region.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### output

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

普通块，不自动计算或播报。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Block content only. No native legend border, form calculation or live region.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

### details

属性 · `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `role` `aria-modal` `dismiss-focus` `aria-pressed` `aria-expanded` `aria-selected` `aria-multiselectable` `aria-activedescendant` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `aria-checked` `aria-orientation` `aria-valuemin` `aria-valuemax` `aria-valuenow` `aria-valuetext` `aria-invalid` `aria-labelledby` `aria-describedby` `aria-required` `tabindex` `autofocus` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className` `open`

首个元素须为 summary，内容使用独立元素。支持静态 open，不支持分组或循环行。

- 默认值 · `{"display": "block", "position": "static"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 布局分类 · `div`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

Requires a leading summary and explicit body elements. Literal open only. No name groups or repeated rows.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

```vue
<details open><summary>More</summary><div>Content</div></details>
```

### summary

属性 · `type` `@click` `@keydown` `@keyup` `disabled` `:disabled` `aria-label` `accessible-label` `aria-labelledby` `aria-describedby` `aria-pressed` `aria-controls` `aria-owns` `aria-haspopup` `aria-disabled` `tabindex` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `popover` `popovertarget` `popovertargetaction` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `aria-current` `@pointerenter` `@pointerleave` `@focus` `@blur` `draggable` `:draggable` `className`

折叠触发器，自动管理激活和展开状态，暂无默认标记。

- 默认值 · `{"alignItems": "center", "disabled": false, "display": "flex", "flexDirection": "row", "justifyContent": "center", "role": "button", "type": "submit"}`
- 内容 · `{"elements": true, "inlineTags": ["span", "br", "strong", "b", "em", "i", "u", "ins", "small", "mark", "code", "kbd", "samp", "var", "cite", "abbr", "time", "data", "dfn"], "mixed": true, "text": true}`
- 激活 · `["click", "Enter", "Space"]`
- 布局分类 · `button`
- 属性别名 · `{"ariaCurrent": "aria-current", "ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "ariaLabel": "aria-label", "className": "class"}`

First child of details. Activation and expanded state are managed by the disclosure. No automatic marker.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

Literal popover requires an independent box. Standard input is required for auto, hint and toggle listeners. A button invoker targets one literal ID.

## 浮层与图形

### dialog

属性 · `v-model` `width` `height` `popover` `gap` `autofocus` `placement` `tab-order` `trap-focus` `cross-offset` `pixel-snap` `restore-focus` `tab-origin` `@close` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

布尔模型。全屏模态宽高均设 100%，锚定弹层可使用自动尺寸。

- 内容 · `{"elements": true, "mixed": false, "text": false}`
- 必需属性 · `["v-model", "width", "height"]`
- 布局分类 · `dialog`
- 属性别名 · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

Use a boolean model and pixel dimensions or 100% on both axes for a viewport modal. Anchored overlays also accept auto dimensions and 100% width. Use below-start to follow the anchor direction, below-left or below-right for a physical edge, and left-start or right-start for top-aligned side placement. Placement may flip at the viewport edge. A comma-separated list of physical candidates uses the supplied order, best fit and cross-axis shifting. Use left or right with start, center or end, and above or below with left, center or right. Read selectedOverlayCandidate() after layout. The above-start placement and signed cross-offset in px require renderer support. Use tab-order=anchor only with popover=manual. Literal restore-focus=false requires a viewport modal and modal-restore-focus plus tab-origin. Literal tab-origin=end requires tab-origin-end and a viewport modal or trapped manual popover.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### img

属性 · `src` `:src` `alt` `:alt` `width` `height` `@load` `@error` `@abort` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

提供替代文本。网络图片须显式启用。

- 默认值 · `{"objectFit": "fill", "objectPosition": "50% 50%"}`
- 内容 · `{"elements": false, "mixed": false, "text": false}`
- 必需属性 · `["src"]`
- 布局分类 · `img`
- 属性别名 · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

The default loader resolves local assets. Enable network-images for HTTP/HTTPS or register an ImageLoader. Custom loaders have priority.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### svg

属性 · `viewBox` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

仅单条静态 path，使用 d 和 fill=currentColor。

- 内容 · `{"elements": true, "mixed": false, "text": false}`
- 必需属性 · `["viewBox"]`
- 布局分类 · `svg`
- 属性别名 · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

Provide one path with fill=currentColor. viewBox and d accept literals or bound geometry strings.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### canvas

属性 · `:source` `id` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

绑定 Rust 图形字段，或用 id 提交脚本批次。用 CSS 设置视口，不支持图形子标签。

- 内容 · `{"elements": false, "mixed": false, "text": false}`
- 来源 · `CanvasSource`
- 布局分类 · `canvas`
- 属性别名 · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

Use a Rust :source or a id for script batches. Set the viewport size in CSS. Shape child elements are unsupported.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### drawing

属性 · `:source` `id` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

绑定 Rust 图形字段，或用 id 提交脚本批次。用 CSS 设置视口，不支持图形子标签。

- 内容 · `{"elements": false, "mixed": false, "text": false}`
- 事件 · `["dblclick"]`
- 来源 · `DrawingSource`
- 布局分类 · `drawing`
- 属性别名 · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

Use a Rust :source or a id for script batches. Set the viewport size in CSS. Shape child elements are unsupported.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.

### surface

属性 · `:source` `width` `height` `:width` `:height` `id` `class` `style` `:class` `:style` `lang` `dir` `v-show` `data-*` `title` `aria-hidden` `aria-busy` `aria-description` `:data-*` `hidden` `:hidden` `@pointerenter` `@pointerleave` `draggable` `:draggable` `className`

外部帧。纹理需兼容的 Windows ANGLE 宿主，离线只验证几何。

- 默认值 · `{"objectFit": "fill", "objectPosition": "50% 50%"}`
- 内容 · `{"elements": false, "mixed": false, "text": false}`
- 必需属性 · `[":source"]`
- 布局分类 · `surface`
- 属性别名 · `{"ariaDescription": "aria-description", "ariaHidden": "aria-hidden", "className": "class"}`

Bind a Rust SurfaceSource. Bitmap accepts packed RGBA8 and supports UI composition. Native child windows require Windows desktop and cannot composite opacity, transforms or rounded clipping. Paired dimensions override intrinsic size. D3D11 texture import requires a compatible Windows ANGLE host with --renderer gles --texture-d3d11. Offline texture trees report geometry only. No Canvas JS context.

Static data-* is metadata. Bound data-* requires a matching CSS equality selector. aria-current requires a semantic target. Title is metadata outside the window, without a tooltip.
