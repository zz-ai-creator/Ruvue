# CSS 支持参考

[English](css.md) · [文档](../README.zh-CN.md) · [JSON](capabilities.json)

[496 项声明探针](css-probes.json) 记录锁定渲染器的编译结果。取值限于样例标签。`wideAccepted` 列出可编译的全局关键字，`renderer` 指出附加能力要求。

每行是一份 Rust 组件的 `ruvue context` 独立探测。接受仅表示该组合无诊断，警告需核查，拒绝仅针对所列样例。绘制效果和浏览器一致性另验。

例如块容器单设 flex-direction 会有警告，同时声明 display:flex 可启用弹性布局。

[取值和限制](../css-scope.zh-CN.md) · [六库对照](../compatibility/libraries.zh-CN.md)

## CLI 声明的能力

- angles · `deg` `grad` `rad` `turn`
- animations · `opacity` `translate` `rotate` `scale` `transform` `transform-origin` `color` `background-color` `background-image` `border-color` `box-shadow` `border-radius` `width` `height` `left` `right` `top` `bottom` `margin` `padding` `column-gap` `row-gap` `d` `offset-distance`
- atomicLines · `{"autoMargins": "zero", "children": ["inline-block", "inline-flex", "inline-grid"], "defaultAtomic": ["button", "svg"], "flexSizing": false, "parentFontStrut": true, "parentFontStrutFor": ["button", "svg", "inline-flex", "vertical-align:middle"], "scope": "homogeneous in-flow children of blocks"}`
- bindings · `{"class": ["string", "object", "array"], "style": ["literal", "string", "object", "array", "null"]}`
- boxAlignment · `{"axes": ["items", "self", "content"], "families": ["align", "justify", "place"], "featureQueries": true, "independentAxes": true, "keywords": ["initial", "inherit", "unset"], "limits": ["no legacy alignment", "no first or last baseline pair", "no left or right positions"], "positionModifiers": ["safe", "unsafe"]}`
- cascade · `{"emptyCustomProperties": true, "exactProperty": true, "rollback": ["revert", "revert-layer"]}`
- conditions · `{"orientation": ["portrait", "landscape"], "supports": {"families": ["gap", "margin", "padding", "inset", "color", "background-color", "appearance", "display", "overflow", "box-sizing", "flex-direction", "flex-wrap", "flex-flow", "font", "font-variant", "text-wrap", "text-wrap-mode"], "operators": ["not", "and", "or"], "partial": true}, "viewportRanges": {"features": ["width", "height", "aspect-ratio", "resolution"], "maxBreakpointsPerAxis": 32, "maxCombinedBands": 512, "resolutionUnits": ["dpi", "dpcm", "dppx", "x"]}, "width": {"and": true, "chained": true, "fractional": true, "maxBreakpoints": 32, "nested": true, "operators": ["<", "<=", "=", ">=", ">"], "screen": true}}`
- detailsContent · `{"layout": "generated box for body children after summary", "limitations": ["no discrete collapse transition", "no dynamic display:contents switching", "inactive rules can retain an unstyled box"], "selector": "details::details-content", "selectors": "source tree", "verifiedInheritance": ["font-size", "color", "custom properties"]}`
- dimensionKeywords · `{"logicalAliases": true, "properties": ["width", "height", "min-width", "min-height", "max-width", "max-height"], "scope": "non-root boxes with supported size declarations", "values": ["initial", "inherit", "unset"]}`
- displayContents · `{"limitations": ["no dynamic switching between contents and a box", "no replaced controls", "no inline formatting context"], "scope": "fixed display on non-root containers", "verified": ["nested flex children", "grid children", "inheritance", "source selectors", "v-show"]}`
- documentCascade · `{"independentLayout": true, "order": ["html", "body", "window"], "remRoot": "html"}`
- edgeBorders · `{"edges": ["top", "right", "bottom", "left", "block", "inline", "block-start", "block-end", "inline-start", "inline-end"], "parts": ["width", "style", "color"], "style": ["solid", "none", "hidden"], "writingMode": "horizontal-tb"}`
- elementPredicates · `{"controls": [":enabled"], "dialogs": [":modal", ":open", ":popover-open"], "editors": [":read-only", ":read-write", "[readonly]"], "language": "inherited literal :lang with subtag prefix", "links": [":any-link"]}`
- fixedLengths · `px` `in` `cm` `mm` `q` `pt` `pc`
- fontPercentages · `font-size` `line-height`
- fontRelativeLengths · `em` `rem`
- fontShorthand · `{"family": "quoted names or identifier lists", "limitations": ["system font keywords", "relative weights", "font stretch"], "lineHeight": "normal, positive number, length or percentage", "prefix": ["normal", "italic", "small-caps", "bold", "integer weight 1-1000"], "size": "positive supported length or percentage"}`
- gridGapAliases · `grid-gap` `grid-row-gap` `grid-column-gap`
- gridKeywords · `{"families": ["grid", "grid-template", "grid-auto-*", "grid-area", "grid-row", "grid-column"], "namedLinesAndAreas": ["shared", "compiled", "rust-view", "static-rust"], "placement": "explicit lines, including equal and reversed lines, remain separate from spans", "values": ["initial", "inherit", "unset"]}`
- gridShorthands · `{"grid": "explicit or one auto-flow axis", "grid-template": "explicit rows / columns"}`
- individualTransforms · `{"dimensions": 2, "order": ["translate", "rotate", "scale", "transform"], "shear": false}`
- interaction · `{"appearance": ["button", "checkbox", "radio", "progress", "select-indicator"], "cursor": ["auto", "default", "pointer", "text", "grab", "grabbing", "crosshair", "move", "col-resize", "row-resize", "ew-resize", "ns-resize", "not-allowed", "no-drop", "none"], "overscrollBehavior": {"boundaryFeedback": "logical deltas, no platform drawing", "boundaryFeedbackRequires": "scroll-chain-axes=1", "independentAxesRequires": "scroll-chain-axes=1", "scope": "wheel-chain-both-axes", "values": ["auto", "contain", "none"]}, "userSelect": {"target": "scene-text", "values": ["auto", "text", "none"]}}`
- intrinsicSizes · `{"gridTracks": ["min-content", "max-content", "fit-content(px or %)"], "height": "stretch or intrinsic on flex and grid items", "minMaxBounds": false, "widthAndFlexBasis": ["min-content", "max-content", "fit-content", "fit-content(px or %)", "stretch"]}`
- itemBlockification · `inline-block` `inline-grid` `inline-flex`
- layoutShorthands · `place-items` `place-content` `place-self` `flex-flow` `gap`
- liveRelations · `{"maxPredicates": 10, "operators": [":checked", ":has(compound)", ":has(> compound)", "+", "~"], "projectedRows": true, "sources": ["type", "class", "static-attribute", "input:checked"]}`
- logicalOverflow · `{"block": "y", "inline": "x"}`
- logicalSelectorAtoms · `type` `class` `static-attribute` `:root` `universal` `compound`
- media · `min-width` `max-width` `prefers-reduced-motion`
- mediaLogic · `{"maxBranches": 128, "maxDepth": 32, "nested": true, "operators": ["not", "and", "or"]}`
- motionTracks · `{"clock": "nanoseconds", "keyframes": "per-property", "multiple": true, "playState": true, "registryDefault": true, "requires": "Ruvis motion-tracks 1", "revision": 1}`
- outline · `{"defaultColor": "currentColor", "shorthandOrder": "any solid components", "styles": ["none", "solid", "auto (native focus)"], "textBox": true, "width": ["px", "thin", "medium", "thick"]}`
- outlineOffset · `signed-px`
- parser · `cssparser`
- pointerEvents · `{"inherited": true, "keyboardFocusUnaffected": true, "requires": "pointer-events=1", "values": ["auto", "none", "initial", "inherit", "unset"]}`
- popover · `{"actions": ["toggle", "show", "hide"], "cancelable": "opening beforetoggle only", "emptyMode": "auto", "events": ["beforetoggle", "toggle"], "focusClearRequires": "element-blur=1", "invoker": "button[popovertarget]", "lightDismiss": ["auto", "hint"], "limitations": ["one literal ID in the same view", "viewport projection", "no modal behavior"], "modes": ["auto", "hint", "manual"], "requiresStandardInput": ["auto", "hint", "beforetoggle", "toggle"], "scope": "literal attributes on independent div, text and button layout boxes", "standardInput": ["raw-input", "edit-preview", "motion-events", "activation-preview"], "state": ":popover-open", "status": "partial"}`
- progressParts · `{"appearance": "none", "limits": ["horizontal", "no indeterminate fill animation", "no inline-size transition"], "range": "HTML value/max, including bindings", "track": "::-webkit-progress-bar", "value": ["::-webkit-progress-value", "::-moz-progress-bar", "::-ms-fill"]}`
- pseudoClassAliases · `{":-moz-focusring": ":focus-visible", ":-moz-placeholder": ":placeholder-shown", ":-ms-input-placeholder": ":placeholder-shown"}`
- pseudoClasses · `hover` `active` `focus` `focus-visible` `focus-within` `disabled`
- sceneTypography · `letter-spacing` `font-feature-settings` `font-variation-settings` `font-kerning` `font-variant` `font-variant-alternates` `font-variant-east-asian` `font-variant-numeric` `font-variant-ligatures` `font-variant-caps`
- scrollbarParts · `{"display": ["none", "block", "initial", "unset"], "limits": ["only suppress or restore host overlay bars on scrollable panels", "no track or thumb styling"], "selector": "::-webkit-scrollbar"}`
- selectIndicator · `{"display": ["none", "block", "inline", "initial", "unset"], "limits": ["single select indicator visibility only", "appearance:none suppresses the indicator", "no picker panel styling"], "selectors": ["::picker-icon", "::-ms-expand"]}`
- selectorFunctions · `{"compound": [":is", ":where", ":not"], "depth": 16}`
- selectorLists · `true`
- selectors · `element` `class` `compound` `descendant` `:root`
- softwareComposite · `{"backdropFilter": ["blur"], "clipped": true, "doublePositionStops": "strictly increasing", "emptyImageSlots": true, "filter": ["blur", "brightness", "contrast", "invert", "opacity", "saturate", "grayscale", "sepia", "hue-rotate", "drop-shadow"], "finalBackgroundColor": true, "gradientImages": ["axis-aligned linear", "corner keyword linear", "radial", "square conic"], "maxBlurPx": 128, "maxFilters": 16, "maxGradientImages": 15, "mixBlendMode": "normal through luminosity", "singleAlphaMask": ["axis-aligned linear", "corner keyword linear", "radial", "square conic"], "tag": "div"}`
- spacingKeywords · `{"families": ["margin", "padding", "inset", "gap"], "logicalAliases": true, "scope": "supported physical and logical edges, row and column gaps on panels", "values": ["initial", "inherit", "unset"]}`
- startingStyle · `{"entry": ["mount", "own or ancestor display:none to visible"], "legacy": ["opacity", "independent scale, rotate and absolute translate with common timing"], "limitations": ["hosts without motion-tracks 1 require zero delay and no combined transform list", "no discrete display transitions"], "registry": ["opacity", "scale", "rotate", "translate", "transform"], "syntax": ["top-level", "nested"], "tracks": ["opacity", "scale", "rotate", "translate", "transform"]}`
- staticAttributes · `{"flags": ["i", "s"], "operators": ["=", "~=", "|=", "^=", "$=", "*="], "values": "ASCII word, hyphen, underscore or empty"}`
- staticMath · `calc` `min` `max` `clamp` `abs` `sign` `sqrt` `pow` `hypot` `exp` `log` `sin` `cos` `tan` `asin` `acos` `atan` `atan2` `mod` `rem`
- stylesheets · `{"blocks": ["global", "scoped"], "exports": "package.metadata.ruvue.styles", "important": true, "imports": ["relative", "package"], "layers": true, "multiple": true, "priority": ["specificity", "source-order", "inline"], "scopeEscapes": [":deep()", ":global()"], "src": true}`
- textBackground · `{"inlineRuns": false, "unclippedRequires": "text-background=1"}`
- textTransform · `none` `uppercase` `lowercase` `capitalize`
- textWrapMode · `wrap` `nowrap`
- transitions · `opacity` `translate` `rotate` `scale` `transform` `transform-origin` `color` `background-color` `background-image` `border-color` `box-shadow` `border-radius` `width` `height` `left` `right` `top` `bottom` `margin` `padding` `column-gap` `row-gap` `d` `offset-distance`
- translate3d · `{"depth": "zero length", "independentTranslate": true, "requires": "Ruvis motion-translate3d-zero 1"}`
- units · `px` `%` `rem` `vw` `vh`
- visibility · `{"inherited": true, "requires": "visibility=1", "values": ["visible", "hidden", "initial", "inherit", "unset"]}`
- dynamicStyles · `{"arrays": true, "keys": ["camelCase", "kebab-case"], "lengthUnits": ["px", "%"], "numericLength": "logical-px", "paint": ["color", "background", "background-color"]}`

## 声明探测

| 元素 | 属性 | 取值 | 结果 |
|---|---|---|---|
| button | `-webkit-appearance` | `button` | 接受  |
| text | `-webkit-user-select` | `none` | 接受  |
| div | `align-content` | `center` | 接受  |
| div | `align-items` | `center` | 接受  |
| div | `align-self` | `stretch` | 接受  |
| button | `appearance` | `none` | 接受  |
| div | `aspect-ratio` | `2 / 1` | 接受  |
| div | `backdrop-filter` | `blur(2px)` | 接受  |
| div | `background` | `#123456` | 接受  |
| div | `background-color` | `rgba(0,0,0,0.5)` | 接受  |
| div | `background-image` | `linear-gradient(to right, red, transparent, blue)` | 接受  |
| div | `border` | `1px solid #000` | 接受  |
| div | `border-block` | `2px solid red` | 接受  |
| div | `border-block-color` | `red` | 接受  |
| div | `border-block-end` | `2px solid red` | 接受  |
| div | `border-block-end-color` | `red` | 接受  |
| div | `border-block-end-style` | `solid` | 接受  |
| div | `border-block-end-width` | `3px` | 接受  |
| div | `border-block-start` | `2px solid red` | 接受  |
| div | `border-block-start-color` | `red` | 接受  |
| div | `border-block-start-style` | `solid` | 接受  |
| div | `border-block-start-width` | `3px` | 接受  |
| div | `border-block-style` | `solid` | 接受  |
| div | `border-block-width` | `3px` | 接受  |
| div | `border-bottom` | `1px solid #000` | 接受  |
| div | `border-bottom-color` | `red` | 接受  |
| div | `border-bottom-style` | `solid` | 接受  |
| div | `border-bottom-width` | `3px` | 接受  |
| div | `border-color` | `#123456` | 接受  |
| div | `border-inline` | `2px solid red` | 接受  |
| div | `border-inline-color` | `red` | 接受  |
| div | `border-inline-end` | `2px solid red` | 接受  |
| div | `border-inline-end-color` | `red` | 接受  |
| div | `border-inline-end-style` | `solid` | 接受  |
| div | `border-inline-end-width` | `3px` | 接受  |
| div | `border-inline-start` | `2px solid red` | 接受  |
| div | `border-inline-start-color` | `red` | 接受  |
| div | `border-inline-start-style` | `solid` | 接受  |
| div | `border-inline-start-width` | `3px` | 接受  |
| div | `border-inline-style` | `solid` | 接受  |
| div | `border-inline-width` | `3px` | 接受  |
| div | `border-left` | `1px solid #000` | 接受  |
| div | `border-left-color` | `red` | 接受  |
| div | `border-left-style` | `solid` | 接受  |
| div | `border-left-width` | `3px` | 接受  |
| div | `border-radius` | `6px` | 接受  |
| div | `border-right` | `1px solid #000` | 接受  |
| div | `border-right-color` | `red` | 接受  |
| div | `border-right-style` | `solid` | 接受  |
| div | `border-right-width` | `3px` | 接受  |
| div | `border-style` | `solid` | 接受  |
| div | `border-top` | `1px solid #000` | 接受  |
| div | `border-top-color` | `red` | 接受  |
| div | `border-top-style` | `solid` | 接受  |
| div | `border-top-width` | `3px` | 接受  |
| div | `border-width` | `1px` | 接受  |
| div | `bottom` | `0` | 接受  |
| div | `box-shadow` | `0 2px 4px #000` | 接受  |
| div | `box-sizing` | `border-box` | 接受  |
| div | `clear` | `both` | 接受  |
| text | `color` | `#123456` | 接受  |
| div | `column-gap` | `4px` | 接受  |
| div | `cursor` | `pointer` | 接受  |
| div | `cursor` | `crosshair` | 接受  |
| div | `cursor` | `progress` | 拒绝 RV9001 |
| div | `direction` | `rtl` | 接受  |
| div | `display` | `flex` | 接受  |
| div | `display` | `grid` | 接受  |
| div | `display` | `block` | 接受  |
| div | `display` | `inline-block` | 接受  |
| div | `display` | `none` | 接受  |
| div | `filter` | `blur(1px)` | 接受  |
| div | `filter` | `invert(100%)` | 接受  |
| div | `flex` | `1` | 接受  |
| div | `flex-basis` | `12px` | 接受  |
| div | `flex-direction` | `column` | 警告 RV9101 |
| div | `flex-flow` | `wrap column` | 警告 RV9101 |
| div | `flex-grow` | `1` | 接受  |
| div | `flex-shrink` | `0` | 接受  |
| div | `flex-wrap` | `wrap` | 警告 RV9101 |
| div | `float` | `left` | 接受  |
| text | `font-family` | `Arial` | 接受  |
| text | `font-size` | `16px` | 接受  |
| text | `font-style` | `italic` | 接受  |
| text | `font-weight` | `600` | 接受  |
| div | `gap` | `4px` | 接受  |
| div | `gap` | `normal` | 接受  |
| div | `grid-area` | `1 / 1 / 2 / 2` | 接受  |
| div | `grid-auto-flow` | `row` | 接受  |
| div | `grid-column` | `1 / 2` | 接受  |
| div | `grid-column-gap` | `1pc` | 接受  |
| div | `grid-gap` | `normal 2pt` | 接受  |
| div | `grid-row` | `1` | 接受  |
| div | `grid-row-gap` | `1mm` | 接受  |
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
| div | `margin` | `max(1q,min(2pc,4px))` | 接受  |
| div | `margin-bottom` | `2px` | 接受  |
| div | `margin-left` | `2px` | 接受  |
| div | `margin-right` | `2px` | 接受  |
| div | `margin-top` | `2px` | 接受  |
| div | `mask-image` | `radial-gradient(circle at bottom 6px right 6px, transparent 6.75px, white 7.25px)` | 接受  |
| div | `max-height` | `100%` | 接受  |
| div | `max-width` | `90vw` | 接受  |
| div | `min-height` | `10vh` | 接受  |
| div | `min-width` | `2rem` | 接受  |
| div | `mix-blend-mode` | `multiply` | 接受  |
| div | `opacity` | `0.5` | 接受  |
| div | `order` | `1` | 拒绝 RV9001 |
| div | `outline` | `2px solid #000` | 接受  |
| div | `outline` | `0` | 接受  |
| div | `outline-offset` | `2px` | 接受  |
| button | `outline-offset` | `0px` | 接受  |
| div | `overflow` | `hidden` | 接受  |
| div | `overflow-block` | `auto` | 接受  |
| div | `overflow-inline` | `hidden` | 接受  |
| text | `overflow-wrap` | `anywhere` | 接受  |
| div | `overflow-x` | `scroll` | 接受  |
| div | `overflow-y` | `auto` | 接受  |
| div | `overscroll-behavior` | `contain` | 接受  |
| div | `overscroll-behavior` | `auto contain` | 接受  |
| div | `padding` | `4px 8px` | 接受  |
| div | `padding` | `clamp(2px,1cm,3in)` | 接受  |
| div | `padding-bottom` | `2px` | 接受  |
| div | `padding-left` | `2px` | 接受  |
| div | `padding-right` | `2px` | 接受  |
| div | `padding-top` | `2px` | 接受  |
| div | `place-content` | `space-between center` | 接受  |
| div | `place-items` | `center end` | 接受  |
| div | `place-self` | `auto` | 接受  |
| div | `pointer-events` | `none` | 接受  |
| div | `position` | `relative` | 接受  |
| textarea | `resize` | `none` | 接受  |
| div | `right` | `0` | 接受  |
| div | `rotate` | `.25turn` | 接受  |
| div | `row-gap` | `4px` | 接受  |
| div | `scale` | `125%` | 接受  |
| text | `text-align` | `center` | 接受  |
| text | `text-decoration` | `underline` | 接受  |
| text | `text-overflow` | `ellipsis` | 接受  |
| text | `text-shadow` | `0 1px 2px black` | 拒绝 RV9001 |
| text | `text-wrap` | `wrap` | 接受  |
| text | `text-wrap-mode` | `nowrap` | 接受  |
| div | `top` | `2px` | 接受  |
| div | `transform` | `translateX(4px)` | 接受  |
| div | `transform` | `rotate(100grad)` | 接受  |
| div | `transition` | `opacity 200ms` | 接受  |
| div | `transition-property` | `opacity` | 接受  |
| div | `translate` | `0 0.5px` | 接受  |
| text | `user-select` | `text` | 接受  |
| text | `user-select` | `all` | 拒绝 RV9001 |
| div | `visibility` | `hidden` | 接受  |
| text | `white-space` | `nowrap` | 接受  |
| div | `width` | `50%` | 接受  |
| div | `width` | `calc(100% - 4px)` | 接受  |
| div | `width` | `2em` | 接受  |
| text | `word-spacing` | `1px` | 接受  |
| div | `z-index` | `2` | 接受  |
