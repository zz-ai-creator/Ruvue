# CSS 支持参考

[English](css.md) · [文档](../README.zh-CN.md) · [JSON](capabilities.json)

每行是一份 Rust 组件的 `ruvue context` 独立探测。接受仅表示该组合无诊断，警告需核查，拒绝仅针对所列样例。绘制效果和浏览器一致性另验。

例如块容器单设 flex-direction 会有警告，同时声明 display:flex 可启用弹性布局。

[取值和限制](../css-scope.zh-CN.md) · [六库对照](../compatibility/libraries.zh-CN.md)

## CLI 声明的能力

- animations · `translateX(%)` `opacity`
- bindings · `{"class": ["string", "object", "array"], "style": ["literal", "string", "object", "array", "null"]}`
- documentCascade · `{"independentLayout": false, "order": ["html", "body", "window"], "remRoot": "html"}`
- fontPercentages · `font-size` `line-height`
- fontRelativeLengths · `em` `rem`
- logicalSelectorAtoms · `type` `static-attribute` `:root`
- media · `min-width` `max-width` `prefers-reduced-motion`
- outlineOffset · `signed-px`
- parser · `cssparser`
- pseudoClasses · `hover` `active` `focus` `focus-visible` `focus-within` `disabled`
- sceneTypography · `letter-spacing` `font-feature-settings` `font-variation-settings`
- selectorLists · `true`
- selectors · `element` `class` `compound` `descendant` `:root`
- stylesheets · `{"blocks": ["global", "scoped"], "exports": "package.metadata.ruvue.styles", "important": true, "imports": ["relative", "package"], "layers": true, "multiple": true, "priority": ["specificity", "source-order", "inline"], "scopeEscapes": [":deep()", ":global()"], "src": true}`
- transitions · `color` `background-color` `opacity` `transform` `height` `width`
- units · `px` `%` `rem` `vw` `vh`
- dynamicStyles · `{"arrays": true, "keys": ["camelCase", "kebab-case"], "lengthUnits": ["px", "%"], "numericLength": "logical-px", "paint": ["color", "background", "background-color"]}`

## 声明探测

| 元素 | 属性 | 取值 | 结果 |
|---|---|---|---|
| div | `align-content` | `center` | 接受  |
| div | `align-items` | `center` | 接受  |
| div | `align-self` | `stretch` | 接受  |
| button | `appearance` | `none` | 接受  |
| div | `aspect-ratio` | `2 / 1` | 接受  |
| div | `background` | `#123456` | 接受  |
| div | `background-color` | `rgba(0,0,0,0.5)` | 接受  |
| div | `background-image` | `linear-gradient(to right, red, transparent, blue)` | 拒绝 RV9001 |
| div | `border` | `1px solid #000` | 接受  |
| div | `border-bottom` | `1px solid #000` | 拒绝 RV9001 |
| div | `border-color` | `#123456` | 接受  |
| div | `border-left` | `1px solid #000` | 拒绝 RV9001 |
| div | `border-radius` | `6px` | 接受  |
| div | `border-right` | `1px solid #000` | 拒绝 RV9001 |
| div | `border-style` | `solid` | 拒绝 RV9001 |
| div | `border-top` | `1px solid #000` | 拒绝 RV9001 |
| div | `border-width` | `1px` | 接受  |
| div | `bottom` | `0` | 接受  |
| div | `box-shadow` | `0 2px 4px #000` | 接受  |
| div | `box-sizing` | `border-box` | 接受  |
| div | `clear` | `both` | 接受  |
| text | `color` | `#123456` | 接受  |
| div | `column-gap` | `4px` | 接受  |
| div | `cursor` | `pointer` | 拒绝 RV9001 |
| div | `direction` | `rtl` | 接受  |
| div | `display` | `flex` | 接受  |
| div | `display` | `grid` | 接受  |
| div | `display` | `block` | 接受  |
| div | `display` | `inline-block` | 拒绝 RV9001 |
| div | `display` | `none` | 接受  |
| div | `filter` | `blur(1px)` | 拒绝 RV9001 |
| div | `flex` | `1` | 接受  |
| div | `flex-basis` | `12px` | 接受  |
| div | `flex-direction` | `column` | 警告 RV9101 |
| div | `flex-grow` | `1` | 接受  |
| div | `flex-shrink` | `0` | 接受  |
| div | `flex-wrap` | `wrap` | 警告 RV9101 |
| div | `float` | `left` | 接受  |
| text | `font-family` | `Arial` | 接受  |
| text | `font-size` | `16px` | 接受  |
| text | `font-style` | `italic` | 接受  |
| text | `font-weight` | `600` | 接受  |
| div | `gap` | `4px` | 接受  |
| div | `grid-area` | `1 / 1 / 2 / 2` | 接受  |
| div | `grid-auto-flow` | `row` | 接受  |
| div | `grid-column` | `1 / 2` | 接受  |
| div | `grid-row` | `1` | 接受  |
| div | `grid-template-columns` | `1fr 1fr` | 接受  |
| div | `grid-template-rows` | `20px 30px` | 接受  |
| div | `height` | `20px` | 接受  |
| div | `inset` | `2px` | 接受  |
| div | `justify-content` | `space-between` | 接受  |
| div | `justify-items` | `center` | 接受  |
| div | `justify-self` | `center` | 接受  |
| div | `left` | `0` | 接受  |
| text | `letter-spacing` | `1px` | 接受  |
| text | `line-height` | `20px` | 接受  |
| div | `margin` | `-2px` | 接受  |
| div | `margin-bottom` | `2px` | 接受  |
| div | `margin-left` | `2px` | 接受  |
| div | `margin-right` | `2px` | 接受  |
| div | `margin-top` | `2px` | 接受  |
| div | `mask-image` | `radial-gradient(circle at bottom 6px right 6px, transparent 6.75px, white 7.25px)` | 接受  |
| div | `max-height` | `100%` | 接受  |
| div | `max-width` | `90vw` | 接受  |
| div | `min-height` | `10vh` | 接受  |
| div | `min-width` | `2rem` | 接受  |
| div | `opacity` | `0.5` | 接受  |
| div | `order` | `1` | 拒绝 RV9001 |
| div | `outline` | `2px solid #000` | 接受  |
| div | `outline-offset` | `2px` | 接受  |
| button | `outline-offset` | `0px` | 接受  |
| div | `overflow` | `hidden` | 接受  |
| text | `overflow-wrap` | `anywhere` | 拒绝 RV9001 |
| div | `overflow-x` | `scroll` | 接受  |
| div | `overflow-y` | `auto` | 接受  |
| div | `padding` | `4px 8px` | 接受  |
| div | `padding-bottom` | `2px` | 接受  |
| div | `padding-left` | `2px` | 接受  |
| div | `padding-right` | `2px` | 接受  |
| div | `padding-top` | `2px` | 接受  |
| div | `pointer-events` | `none` | 拒绝 RV9001 |
| div | `position` | `relative` | 接受  |
| textarea | `resize` | `none` | 接受  |
| div | `right` | `0` | 接受  |
| div | `row-gap` | `4px` | 接受  |
| text | `text-align` | `center` | 接受  |
| text | `text-decoration` | `underline` | 接受  |
| text | `text-overflow` | `ellipsis` | 接受  |
| text | `text-shadow` | `0 1px 2px black` | 拒绝 RV9001 |
| div | `top` | `2px` | 接受  |
| div | `transform` | `translateX(4px)` | 接受  |
| div | `transition` | `opacity 200ms` | 接受  |
| div | `transition-property` | `opacity` | 拒绝 RV9001 |
| div | `translate` | `0 0.5px` | 接受  |
| div | `visibility` | `hidden` | 拒绝 RV9001 |
| text | `white-space` | `nowrap` | 接受  |
| div | `width` | `50%` | 接受  |
| div | `width` | `calc(100% - 4px)` | 接受  |
| div | `width` | `2em` | 接受  |
| text | `word-spacing` | `1px` | 拒绝 RV9001 |
| div | `z-index` | `2` | 接受  |
