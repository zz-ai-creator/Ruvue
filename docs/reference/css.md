# CSS reference

[简体中文](css.zh-CN.md) · [Docs](../README.md) · [JSON](capabilities.json)

The [496 declaration probes](css-probes.json) record compile outcomes on the locked renderer. Each value is scoped to its sample tag. `wideAccepted` lists accepted CSS-wide keywords. A `renderer` entry specifies an additional capability requirement.

Each row is one isolated Rust component checked with `ruvue context`. Accepted means no diagnostic for this combination. A warning needs inspection. Rejection applies to this sample. No row certifies painting or browser parity.

For example, flex-direction alone warns on a block. Set display:flex on the container.

[Values and limits](../css-scope.md) · [Library comparisons](../compatibility/libraries.md)

## CLI declarations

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

## Declaration probes

| Element | Property | Value | Result |
|---|---|---|---|
| button | `-webkit-appearance` | `button` | accepted  |
| text | `-webkit-user-select` | `none` | accepted  |
| div | `align-content` | `center` | accepted  |
| div | `align-items` | `center` | accepted  |
| div | `align-self` | `stretch` | accepted  |
| button | `appearance` | `none` | accepted  |
| div | `aspect-ratio` | `2 / 1` | accepted  |
| div | `backdrop-filter` | `blur(2px)` | accepted  |
| div | `background` | `#123456` | accepted  |
| div | `background-color` | `rgba(0,0,0,0.5)` | accepted  |
| div | `background-image` | `linear-gradient(to right, red, transparent, blue)` | accepted  |
| div | `border` | `1px solid #000` | accepted  |
| div | `border-block` | `2px solid red` | accepted  |
| div | `border-block-color` | `red` | accepted  |
| div | `border-block-end` | `2px solid red` | accepted  |
| div | `border-block-end-color` | `red` | accepted  |
| div | `border-block-end-style` | `solid` | accepted  |
| div | `border-block-end-width` | `3px` | accepted  |
| div | `border-block-start` | `2px solid red` | accepted  |
| div | `border-block-start-color` | `red` | accepted  |
| div | `border-block-start-style` | `solid` | accepted  |
| div | `border-block-start-width` | `3px` | accepted  |
| div | `border-block-style` | `solid` | accepted  |
| div | `border-block-width` | `3px` | accepted  |
| div | `border-bottom` | `1px solid #000` | accepted  |
| div | `border-bottom-color` | `red` | accepted  |
| div | `border-bottom-style` | `solid` | accepted  |
| div | `border-bottom-width` | `3px` | accepted  |
| div | `border-color` | `#123456` | accepted  |
| div | `border-inline` | `2px solid red` | accepted  |
| div | `border-inline-color` | `red` | accepted  |
| div | `border-inline-end` | `2px solid red` | accepted  |
| div | `border-inline-end-color` | `red` | accepted  |
| div | `border-inline-end-style` | `solid` | accepted  |
| div | `border-inline-end-width` | `3px` | accepted  |
| div | `border-inline-start` | `2px solid red` | accepted  |
| div | `border-inline-start-color` | `red` | accepted  |
| div | `border-inline-start-style` | `solid` | accepted  |
| div | `border-inline-start-width` | `3px` | accepted  |
| div | `border-inline-style` | `solid` | accepted  |
| div | `border-inline-width` | `3px` | accepted  |
| div | `border-left` | `1px solid #000` | accepted  |
| div | `border-left-color` | `red` | accepted  |
| div | `border-left-style` | `solid` | accepted  |
| div | `border-left-width` | `3px` | accepted  |
| div | `border-radius` | `6px` | accepted  |
| div | `border-right` | `1px solid #000` | accepted  |
| div | `border-right-color` | `red` | accepted  |
| div | `border-right-style` | `solid` | accepted  |
| div | `border-right-width` | `3px` | accepted  |
| div | `border-style` | `solid` | accepted  |
| div | `border-top` | `1px solid #000` | accepted  |
| div | `border-top-color` | `red` | accepted  |
| div | `border-top-style` | `solid` | accepted  |
| div | `border-top-width` | `3px` | accepted  |
| div | `border-width` | `1px` | accepted  |
| div | `bottom` | `0` | accepted  |
| div | `box-shadow` | `0 2px 4px #000` | accepted  |
| div | `box-sizing` | `border-box` | accepted  |
| div | `clear` | `both` | accepted  |
| text | `color` | `#123456` | accepted  |
| div | `column-gap` | `4px` | accepted  |
| div | `cursor` | `pointer` | accepted  |
| div | `cursor` | `crosshair` | accepted  |
| div | `cursor` | `progress` | rejected RV9001 |
| div | `direction` | `rtl` | accepted  |
| div | `display` | `flex` | accepted  |
| div | `display` | `grid` | accepted  |
| div | `display` | `block` | accepted  |
| div | `display` | `inline-block` | accepted  |
| div | `display` | `none` | accepted  |
| div | `filter` | `blur(1px)` | accepted  |
| div | `filter` | `invert(100%)` | accepted  |
| div | `flex` | `1` | accepted  |
| div | `flex-basis` | `12px` | accepted  |
| div | `flex-direction` | `column` | warning RV9101 |
| div | `flex-flow` | `wrap column` | warning RV9101 |
| div | `flex-grow` | `1` | accepted  |
| div | `flex-shrink` | `0` | accepted  |
| div | `flex-wrap` | `wrap` | warning RV9101 |
| div | `float` | `left` | accepted  |
| text | `font-family` | `Arial` | accepted  |
| text | `font-size` | `16px` | accepted  |
| text | `font-style` | `italic` | accepted  |
| text | `font-weight` | `600` | accepted  |
| div | `gap` | `4px` | accepted  |
| div | `gap` | `normal` | accepted  |
| div | `grid-area` | `1 / 1 / 2 / 2` | accepted  |
| div | `grid-auto-flow` | `row` | accepted  |
| div | `grid-column` | `1 / 2` | accepted  |
| div | `grid-column-gap` | `1pc` | accepted  |
| div | `grid-gap` | `normal 2pt` | accepted  |
| div | `grid-row` | `1` | accepted  |
| div | `grid-row-gap` | `1mm` | accepted  |
| div | `grid-template-columns` | `1fr 1fr` | accepted  |
| div | `grid-template-rows` | `20px 30px` | accepted  |
| div | `height` | `20px` | accepted  |
| div | `inset` | `2px` | accepted  |
| div | `justify-content` | `space-between` | accepted  |
| div | `justify-items` | `center` | accepted  |
| div | `justify-self` | `center` | accepted  |
| div | `left` | `0` | accepted  |
| text | `letter-spacing` | `1px` | accepted  |
| text | `line-height` | `20px` | accepted  |
| div | `margin` | `-2px` | accepted  |
| div | `margin` | `max(1q,min(2pc,4px))` | accepted  |
| div | `margin-bottom` | `2px` | accepted  |
| div | `margin-left` | `2px` | accepted  |
| div | `margin-right` | `2px` | accepted  |
| div | `margin-top` | `2px` | accepted  |
| div | `mask-image` | `radial-gradient(circle at bottom 6px right 6px, transparent 6.75px, white 7.25px)` | accepted  |
| div | `max-height` | `100%` | accepted  |
| div | `max-width` | `90vw` | accepted  |
| div | `min-height` | `10vh` | accepted  |
| div | `min-width` | `2rem` | accepted  |
| div | `mix-blend-mode` | `multiply` | accepted  |
| div | `opacity` | `0.5` | accepted  |
| div | `order` | `1` | rejected RV9001 |
| div | `outline` | `2px solid #000` | accepted  |
| div | `outline` | `0` | accepted  |
| div | `outline-offset` | `2px` | accepted  |
| button | `outline-offset` | `0px` | accepted  |
| div | `overflow` | `hidden` | accepted  |
| div | `overflow-block` | `auto` | accepted  |
| div | `overflow-inline` | `hidden` | accepted  |
| text | `overflow-wrap` | `anywhere` | accepted  |
| div | `overflow-x` | `scroll` | accepted  |
| div | `overflow-y` | `auto` | accepted  |
| div | `overscroll-behavior` | `contain` | accepted  |
| div | `overscroll-behavior` | `auto contain` | accepted  |
| div | `padding` | `4px 8px` | accepted  |
| div | `padding` | `clamp(2px,1cm,3in)` | accepted  |
| div | `padding-bottom` | `2px` | accepted  |
| div | `padding-left` | `2px` | accepted  |
| div | `padding-right` | `2px` | accepted  |
| div | `padding-top` | `2px` | accepted  |
| div | `place-content` | `space-between center` | accepted  |
| div | `place-items` | `center end` | accepted  |
| div | `place-self` | `auto` | accepted  |
| div | `pointer-events` | `none` | accepted  |
| div | `position` | `relative` | accepted  |
| textarea | `resize` | `none` | accepted  |
| div | `right` | `0` | accepted  |
| div | `rotate` | `.25turn` | accepted  |
| div | `row-gap` | `4px` | accepted  |
| div | `scale` | `125%` | accepted  |
| text | `text-align` | `center` | accepted  |
| text | `text-decoration` | `underline` | accepted  |
| text | `text-overflow` | `ellipsis` | accepted  |
| text | `text-shadow` | `0 1px 2px black` | rejected RV9001 |
| text | `text-wrap` | `wrap` | accepted  |
| text | `text-wrap-mode` | `nowrap` | accepted  |
| div | `top` | `2px` | accepted  |
| div | `transform` | `translateX(4px)` | accepted  |
| div | `transform` | `rotate(100grad)` | accepted  |
| div | `transition` | `opacity 200ms` | accepted  |
| div | `transition-property` | `opacity` | accepted  |
| div | `translate` | `0 0.5px` | accepted  |
| text | `user-select` | `text` | accepted  |
| text | `user-select` | `all` | rejected RV9001 |
| div | `visibility` | `hidden` | accepted  |
| text | `white-space` | `nowrap` | accepted  |
| div | `width` | `50%` | accepted  |
| div | `width` | `calc(100% - 4px)` | accepted  |
| div | `width` | `2em` | accepted  |
| text | `word-spacing` | `1px` | accepted  |
| div | `z-index` | `2` | accepted  |
