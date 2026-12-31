# CSS Lite scope for Ruvis

[Native motion tracks and renderer requirements](css-motion.md)

English · [Chinese (Simplified)](css-scope.zh-CN.md)

Ruvue implements the following CSS features for Ruvis.

Text fields, textareas, buttons and selects have their own browser-style font, padding, border and background before author rules. Normal controls use Arial at 13⅓px and textareas prefer NSimSun with a monospace fallback. Intrinsic editor widths and inline button baselines approximate Windows Chrome. Specify form typography and dimensions for predictable cross-platform sizing.

In normal block flow, buttons and inline-block or inline-flex containers with automatic width shrink to fit the available line, subject to their intrinsic minimum. Their text can wrap unless the inherited or explicit white-space rule prevents it. Explicit widths and flex or grid item sizing still apply.

## Basic syntax

Area | Accepted subset | Boundary
---|---|---
Selectors | `:root`, `div`, `div.a.b`, `.class`, `class="a b"`, `:class="{ dark: dark }"` | Class descendants such as `.field:focus-within .bar` are supported. Each space requires a strict ancestor.
Variables | `--name`, `var(--name)` | Inherited with nested references and fallbacks.
Sizing | `width`, `height`, `min/max-width`, `min/max-height` | Non-root nodes. Logical px, 0, %, auto. `window` size uses attributes.
Spacing | `padding`, `margin`, `gap`, `row-gap`, `column-gap` | Nonnegative px, 0 or %. Physical side longhands for padding and margin. One or two gap values.
Placement | `position: relative/absolute`, `top/right/bottom/left`, `aspect-ratio` | Physical offsets.
Flex | `display: flex`, `flex-direction`, `flex-wrap`, `flex-grow`, `flex-shrink`, `flex-basis` | Row by default.
Alignment | `align-items`, `align-self`, `align-content`, `justify-content` | start, end, center, stretch, flex-start, flex-end. Content also accepts space-between, space-around, space-evenly.
Grid | `grid-template-{columns,rows,areas}`, `grid-auto-{columns,rows,flow}`, `grid-area`, `grid-row`, `grid-column` | Explicit and implicit tracks accept px, %, auto, fr and simple minmax(). Both axes support dense flow, named lines, signed indices, spans and start/end longhands.
Paint | `background`, `background-color`, `border-radius` | Hex, named colors, rgb() and rgba(). Uniform or per-corner radii in px, no implied child clipping.
Text | `color`, `font-size`, `font-weight` | Inherited RGB, pixel size and integer weight 1–1000.
Motion | `transition: background-color 160ms` | Comma-separated transitions with durations in ms or s.

## Layout and bindings

The [gallery](../crates/ruvue-backend-ruvis/examples/Styles.rv) uses Ruvis `native-style` revision 1. CSS is compiled before startup. The runtime selects precompiled variants by parent style, class switches, control state and appearance.

- `gap` accepts row then column. `inset`, `margin` and `padding` accept one to four values in CSS order. Negative px and percentages apply only to margins and offsets. Later longhands override expanded shorthands.
- `flex` accepts `none`, `initial`, `auto` or one to three components. Grid accepts named lines in `repeat(n, tracks)` with up to 256 tracks per axis. Quote each equal-width area row, separate cells with whitespace and use dots for gaps. Every named area must form a rectangle.
- `display: none` retains mounted state while hiding non-root subtrees. `v-if` removes instances. Containers also support `display: block`. Item and self alignment accept `baseline`. Ruvis uses shaped text baselines. A `window` with explicit `display: flex` defaults to row direction. An unstyled `window` stacks children vertically.
- `box-sizing` defaults to `content-box` on ordinary content, text fields and textareas. Windows, buttons, selects and choice indicators keep `border-box`. Existing fixed-size panels that include padding or borders need an explicit `box-sizing: border-box`. Use one to four pixel values for `border-width` or set individual side widths. Set one to four `border-color` values in top, right, bottom, left order or use longhands such as `border-left-color`. Supported containment values are `none`, `layout`, `paint` and `content` (layout plus paint). Size containment is unavailable.
- `overflow` accepts one value or an x/y pair with `overflow-x` and `overflow-y` overrides. Visible, hidden and clip disable scrolling. Explicit visible lets descendants paint and receive hits beyond that axis. Ordinary containers default to visible. When the other axis is hidden, auto or scroll, visible computes to auto and clip computes to hidden. Use explicit hidden or clip to contain overflowing content. When both axes explicitly clip overflow, the rounded padding edge clips descendant paint and hit testing. The panel background and border are painted once. Unequal adjacent border widths use the larger inset for a circular inner corner. Auto and scroll enable each axis independently and both use Taffy Scroll reservation. `scrollbar-width` only reserves space. Auto and none reserve zero, thin reserves 8px and CSS Lite also accepts nonnegative pixel lengths. This does not draw indicators.
- On scrollable panels, `::-webkit-scrollbar { display:none }` suppresses overlay bars without disabling scrolling. Block, initial and unset restore the host preference (`scrollbars="auto"` enables bars). Track and thumb styles are not supported.
- On single selects, `::picker-icon` and the `::-ms-expand` alias address the native indicator. Display none hides it, while block, inline, initial and unset restore it when appearance allows. This subset changes visibility only. It does not change the owner display, provide arbitrary icon content, enable base-select or style the picker popup.
- The native [Tracks.rv](../crates/ruvue-backend-ruvis/tests/fixtures/parity/Tracks.rv) test checks a spanning area, named lines, implicit tracks, asymmetric borders and two-axis gutter geometry.
- In block layout, `float` accepts none, left and right. `clear` also accepts both. In a `display: block` container, ordinary `text` with `white-space: normal` uses per-line space beside sibling floats. Explicit display, independent formatting contexts and absolute positioning keep their own layout rules.
- Ordinary `text-align: start | end | left | center | right` only aligns text and clears inherited block alignment. The `-webkit-left`, `-webkit-center` and `-webkit-right` values and their `-moz-` equivalents also enable legacy block alignment. Use `auto` to restore defaults.
- Combine `flex-wrap: balance` with wrap or wrap-reverse in either order. `flex-line-count` accepts integers from 1 through 65535 and defaults to 1. Balanced layouts use the count as a requested minimum. Multi-line layouts divide definite cross-axis measurement space across the requested lines. Ordinary wrap does not force line breaks and nowrap ignores the count.
- [Flow.rv](../crates/ruvue-backend-ruvis/tests/fixtures/parity/Flow.rv) checks floats, clearance, block alignment and four equal items laid out as 3+1, balanced 2+2 and reversed 2+2.

### Dynamic classes and inline style

- `:class="['meter', { active }]"` supports literal names, object shorthand, arrays and conditional expressions with statically known class names in both branches. See [scope, specificity and source order](stylesheets.md).
- `:style="[{ width: '80px', flexGrow: 0 }, { width: n + 'px', backgroundColor: tint }]"` accepts objects with static keys, shorthand and arrays. Later objects override the same key. Duplicate keys in one object are errors. Use `flexGrow` or quoted `'flex-grow'`. Keep hyphenated names in CSS. An empty string or null expression restores the stylesheet value.
- On `div`, `button` and standalone text boxes, bind `:style="{ borderRadius: radius }"` to one nonnegative logical pixel value or px string. Percentages are unsupported. An empty string restores stylesheet radii. Important physical and logical corners take precedence. Text radii round solid borders. Background fill on ordinary text remains unsupported.
- Supported properties cover dimensions and their limits, physical offsets, uniform padding, margin, gap, flex grow/shrink/basis, panel background and inherited text color. Use #RGB, #RRGGBB, #RRGGBBAA or transparent.
- Prefer explicit px or percentage strings. Existing numeric length bindings still use logical pixels. Migrate length expressions to include units first. Keep flex-grow and flex-shrink unitless. Nonzero lengths in static CSS require units.

## Paint, text and interaction

- `outline: auto` retains the native keyboard focus ring. Supply a visible `:focus-visible` alternative when using `outline: none`. Pressing the same keyboard-focused target preserves focus styling.
- The legacy pseudo-class `:-moz-focusring` uses the same input modality and focus state as `:focus-visible`. This does not implement the `::-moz-focus-inner` or `::-moz-focus-outer` boxes.
- Solid outline components can appear in any order. Width defaults to medium. Thin, medium and thick map to 1, 3 and 5 logical pixels. Color defaults to currentColor and style to none. The shorthand resets all three components and preserves the independent offset. Longhands accept inherit, initial and unset. Auto uses native focus only. Dashed and dotted strokes remain unsupported.
- Solid outlines on panels and ordinary text boxes accept signed logical pixels for `outline-offset`. Positive offsets leave a gap, negative offsets move inward, and zero or omission places the stroke against the edge. Layout and hit testing are unchanged.
- Ordinary text supports solid borders, signed pixel letter spacing, four-byte OpenType feature tags and variable font axes. Typography settings inherit and reset with `normal`. Editors do not support these extensions. Buttons use the button theme for `appearance: button` and retain author background and border overrides.
- Tab leaves the document at a nonmodal boundary. Modal navigation remains cyclic.
- Use `.field::placeholder { color: var(--hint); }` to style an input hint independently. A state such as `.field:disabled::placeholder` may precede the pseudo-element. Placeholder color accepts currentColor and inheritance from the editor. Opacity multiplies the color alpha. Local custom properties do not affect typed text. Font and layout declarations on the placeholder remain unsupported.
- The double-colon pseudo-elements `::-webkit-input-placeholder`, `::-moz-placeholder` and `::-ms-input-placeholder` enter the same hint cascade. Single-colon `:-moz-placeholder` and `:-ms-input-placeholder` match the owner through `:placeholder-shown`, including when the field is focused and empty. This uses the current state model, without emulating historical browser focus quirks.
- Single-line input uses CSS font family, size, weight, color, line height, direction, border and resolved layout padding. Unspecified padding is zero. See [CSS comparison](css-parity.md).

- Use `transparent` or `#RRGGBBAA` for alpha. Panels accept `border: 1px solid #abc`, `border-color`, one to four clockwise radii starting at top left, individual corner longhands and comma-separated outer shadows with pixel lengths. Use `box-shadow: 0 8px 16px #00000024, 0 0 2px rgba(0, 0, 0, 0.12)`. The first layer is closest to the viewer. Inset layers can accompany outer shadows. The first inset layer paints above subsequent inset layers. Use `box-shadow: 0 0 0 1px #000 inset` for a stroke inside the border. Inset layers require zero offsets and zero blur. A positive spread paints a stroke and zero spread paints nothing. Use `outline: none` only when the replacement focus indicator remains visible. Each layer needs x and y offsets, with optional nonnegative blur and signed spread. Omitted colors and `currentColor` use the computed text color including alpha. The `inset` keyword can precede or follow the color or length group, but cannot split the lengths. Use `none` to clear all shadows. Ancestors can clip shadows. Set `overflow: visible` on the dialog when a child paints the popup shadow.
- Text inherits a comma-separated `font-family` list, positive px `line-height`, `text-align` (start, end, left, center, right) and `white-space` (normal, nowrap). Apply `text-overflow: ellipsis` to a single-line Text node. Wrapping and ellipsis cannot be combined.
- Use one of `:hover`, `:active`, `:focus`, `:focus-within`, `:focus-visible` or `:disabled` per class. Hover, active and focus-within include ancestor paths. Disable with `disabled` or `:disabled="locked"`. Each class or pseudo-class contributes one unit of specificity. Source order breaks ties. Inline bindings apply last.
- `color-scheme: light dark` follows the desktop. Override with `light` or `dark` on a subtree. Use `light-dark(#fff, #123)` for two literal colors on background, foreground or border color. Whole-value `var(--name, fallback)` resolves inherited tokens and local overrides. Cycles fail when referenced.

Both `light dark` and `dark light` honor an explicit desktop preference. `normal` uses the host appearance. The older `system` spelling still parses.

```sh
ruvue preview crates/ruvue-backend-ruvis/examples/Styles.rv --backend ruvis
ruvue test crates/ruvue-backend-ruvis/examples/Styles.rv --backend ruvis --scenario crates/ruvue-backend-ruvis/examples/styles.json --json
```

## Composition and responsive layout

The [responsive example](../crates/ruvue-backend-ruvis/examples/Responsive.rv) uses [cssparser](https://docs.rs/cssparser/) for stylesheets, rules and declarations and [cssparser-color](https://docs.rs/cssparser-color/) for colors at compile time. Ruvue checks supported values and emits Ruvis parameters. The runtime selects compiled variants and evaluates dimensions. Dynamic `:style` bindings retain the narrower value set above.

- `window` defaults to a column and ordinary flex containers to a row. `flex: 1` expands to `1 1 0%`. Text defaults to 16 logical pixels. The root font size determines `rem` with an initial reference of 16 pixels. Children inherit custom properties with references resolved at the declaring level.
- For a standalone window, styles cascade independently on html (also :root), body and window, in that inheritance order. The initial root font size is 16px. The computed html size determines rem even when body or window overrides its font. When CSS targets the document, html and body use separate block boxes with author margins, padding and borders. The root establishes a formatting context. Its background paints the viewport once. A transparent root without a background image propagates the body background instead. The host starts with zero margins. Document scrolling and background image positioning remain incomplete. A font size in em or percent uses the parent font size. Other em lengths and percentage line heights use the computed font size of the element, including after variable substitution and inside supported calc expressions.
- A standalone document has an opaque page color beneath all CSS backgrounds. It defaults to white and switches to `#121212` when the host prefers dark or `html` requests a dark-only scheme. A scheme on `body` or a subtree leaves the page color unchanged. Explicit box colors still paint over it. This requires Ruvis `viewport-background` revision 1.
- Leading :is() and :where() accept lists of type selectors, static attribute tests and :root. The former uses the highest argument specificity and the latter contributes zero. A disabled presence test on native controls follows their runtime disabled state. Arbitrary bound attributes and general compound arguments remain outside this subset.
- `calc()` supports like-unit sums and differences, scalar multiplication and division, and parentheses. Dimensions, limits and offsets accept `vw` and `vh`. Mixing percentages with other lengths requires a known parent content size derived from declared dimensions and fixed padding. Subsequent flex redistribution and bound parent sizes are outside that calculation.
- Static math accepts finite `abs()`, `sign()`, `hypot()`, `mod()`, `rem()` and `atan2()` on matching numbers, absolute lengths, angles or times. `sqrt()`, `pow()`, `log()`, `exp()` and inverse single-argument trig functions require numbers. `sin()`, `cos()` and `tan()` take angles or numbers in radians. Math expressions accept `pi` and `e`. Evaluation uses finite f32 values after substitution. Unresolved percentages, viewport bases, singular tangents and non-finite results are outside this subset. Feature queries use a separate grammar and do not yet evaluate these functions.
- Use up to 32 distinct logical pixel thresholds, including fractions with inclusive `@media (min-width: 600px)` and `max-width` rules. The inclusive range forms `(width >= 40rem)` and `(width <= 768px)` also work. Media em and rem use the initial 16px font. Nested queries and conjunctions intersect their width ranges and motion preferences. Screen media types accept `screen and` or `only screen and`.
- Media conditions accept not, and, or and nested parentheses. Group mixed operators and parenthesize alternatives following a media type. In `not screen and (...)`, negation covers the entire branch. Width, height, aspect ratio, orientation, resolution, color scheme and reduced motion use the existing environment inputs. Open intervals use adjacent f32 values. Queries allow 32 levels and 128 expanded branches. Unknown environmental features still produce diagnostics under negation.
- Feature queries support `not`, `and`, `or` and parentheses for a subset of display, appearance, overflow and color tests. Unsupported query syntax remains diagnostic. Color tests use the paint parser. A false feature test skips its block, including keyframes.
- Static attributes support `=`, `~=`, `|=`, `^=`, `$=`, `*=`, and ASCII `i` or `s` flags for values made of ASCII letters, digits, underscores and hyphens, including empty strings. Combine static attributes, classes, types and nested compound arguments in `:is()`, `:where()` and `:not()` up to depth 16. Live views track checkbox and radio `:checked`, `:has(compound)`, `:has(> compound)`, adjacent and subsequent siblings on projected rows. Up to ten distinct live relationship predicates fit in the state key. This subset excludes arbitrary selector chains inside `:has()`, general sibling chains, inline text fragments without a scene node, and binding arbitrary attributes as selector inputs.
- Custom properties may have empty values. Direct `revert` and `revert-layer` roll back matching property names before token and animation resolution. This does not expand every shorthand into its longhands. Static math preserves angle and time dimensions. Flex and grid items blockify inline-flex, inline-grid and inline-block. In a block containing only in-flow atomic inline boxes, default buttons, inline-flex, inline SVG and middle-aligned items use the parent font strut for baseline alignment. Buttons keep their intrinsic auto width in block flow. An explicit display declaration controls their outer participation. Mixed inline formatting remains limited.
- With renderer capability `background-color-clip=1`, `background-clip: border-box | padding-box | content-box` selects the painting area of a solid background. `background` resets the clip, and `background-color` retains it. Inner clipping excludes gradients and background images. The border, foreground, descendants and hit area keep their own geometry.
- When every in-flow child of a block is an atomic inline box, flex sizing and align-self do not apply to the items. Auto margins resolve to zero and nowrap permits overflow. With `inline-middle`, `vertical-align: middle` places the center of the margin box half the parent font’s x-height above the baseline. Actual flex and grid items retain their own layout semantics. Mixed inline content and other vertical alignment modes remain limited.
- Uniform solid, hidden and absent borders use layout widths. A three-stop axial gradient may omit direction and positions. The supported stop positions start at zero, end at one and increase strictly. Computed foreground ink supplies explicit `currentColor` for uniform border and outline colors.
- Regular scene text supports kerning, numeric variants, ligatures and small caps through OpenType settings. Explicit feature tags win and the font must contain the glyphs. Text case uses Unicode upper/lower mappings and basic word-initial capitalization. Language-specific tailoring, synthetic small caps and editor contents are outside this subset.
- A block containing adjacent text spans can keep separate inline boxes by setting `display:inline` on a span. Siblings with default inline display participate in the same line. Each box follows the font ascent and descent, while line height sets the baseline spacing. Width and height do not size these non-replaced boxes. Flex and grid items retain their own sizing.
- Spans shaped together in a sentence share a line height. Explicit `line-height` values are supported when they compute to the paragraph's line height. A different value requires separate run metrics and produces a diagnostic.
- RVUI v12 uses IR 46. Regenerate older views and their hosts together with `ruvue prepare`.
- Use `mask-image: radial-gradient(circle at bottom 6px right 6px, transparent 6.75px, white 7.25px)` to mask an entire composited subtree. The center defaults to the middle of the border box. Specify `at center` or two perpendicular edges with pixel offsets in either order. Exactly two color stops with increasing nonnegative pixel radii control alpha. Use `none` to clear the mask. Hit testing is unchanged. Native child windows cannot be masked.
- CSS `z-index: auto` lets eligible positioned decorations participate in the enclosing stacking context. Explicit zero isolates the subtree. This applies only to positive-level, non-interactive leaf decorations without a clipping or compositing boundary.
- Use group `opacity`, integer sibling `z-index` and horizontal or vertical two-color `linear-gradient()`. Write transforms in the order `translateX(8px) rotate(5deg) scale(0.9)`. Each stage is optional. Translation also accepts translate, translateY and [translate3d with zero depth](css-motion.md). Centered transforms use inverse hit testing.
- Positive transition durations retain submillisecond precision. At time zero, `0.01ms` shows the starting value and `0ms` applies the target immediately.
- `transition` supports panel `background-color`, uniform `border-color`, foreground `color` on text and SVG `currentColor`, opacity, transform, width and height. Each track accepts CSS timing keywords or cubic Bézier curves. RGB and RGBA paints interpolate in premultiplied sRGB. A new target starts from the sampled color with the declared duration. Side-specific borders and gradient stops do not interpolate. Use `transition: none` to stop active transitions.
- Panels accept a three-stop `background-image` over their background color. Use a cardinal direction, explicit endpoints at 0% and 100%, and one interior percentage. Stops can use theme colors or transparent.
- A single `animation: name duration linear infinite` references top-level `@keyframes` in the same stylesheet. Use two percentage `translateX` endpoints relative to the element width, or opacity at 0%, 50% and 100%. Set `animation: none` to stop. Other timing functions, finite repeats and multiple animations are unsupported.
- Use `@media (prefers-reduced-motion: reduce)` or `no-preference` to select a variant. The preference is sampled at startup on Windows desktop and defaults to no preference where unavailable. Override it in tree, render and test with `--motion reduce|no-preference|system`.

## Acceptance

For each addition, test valid and invalid source, inspect `tree` at widths 640 and 840, compare `render` at 1× and 2× and replay relevant `test` interactions. Reject unsupported combinations explicitly.

### Keyboard navigation

Use `.action:focus:input-modality(keyboard)` to style the focused element while the window is in keyboard navigation mode. The Ruvue extension `.action:focus-visible:input-modality(keyboard)` also requires `:focus-visible`. A pointer press exits keyboard mode even if the focused element keeps matching `:focus-visible`. Hover and explicit focus alone do not switch modes. A navigation key can restore the style without moving focus. Keep a visible focus indicator for keyboard users.

Direct `<style src="...">` imports can recover from unsupported selector branches, rules and declarations with warnings on stderr. Inline styles and nested `@import` retain strict checks. See [compatibility priorities, regression steps and coverage](../tools/css-compat/README.md).

Static utility classes such as `sm:px-8` match escaped CSS selectors such as `.sm\:px-8`. A binding such as `:data-theme="dark ? 'dark' : 'light'"` selects matching stylesheet equality rules at runtime. Ruvis currently draws a solid outer outline flush with the border. Positive outline offsets are unsupported. Direct external CSS warns and skips the offset. Strict CSS reports an error. Neither path synthesizes shadows.

Logical padding and margin pairs use the computed direction after variable substitution in horizontal writing mode. Two-stop `color-mix()` supports sRGB, linear sRGB, OKLab and OKLCH with shorter hue interpolation. See the [observed differences and reproductions](../tools/css-compat/DIFFERENCES.md).

## Stylesheet calculation and native input

The [generated inventory](reference/css.md) lists accepted probes and diagnostics. Dynamic style bindings have a narrower, separate contract.

- **Parsing** Property names are ASCII case insensitive except custom properties. The three grid gap aliases and selected vendor spellings use canonical property validation. Absolute lengths use 96 CSS pixels per inch, including cm, mm, q, pt and pc. Angles include deg, grad, rad and turn. A zero outline clears the ring. Flex and Grid resolve normal gaps to zero.
- **Cascade** The cascade expands flex-flow and one or two keyword place-items, place-self and place-content values after variable substitution. Both axes must accept their values. Static calc, min, max and clamp support numbers and lengths whose relative terms agree for comparisons. Comparing percentages with absolute pixels at layout time remains unsupported. Individual 2D translate, rotate and scale precede the ordered transform list. Scale accepts percentages. Translation requires resolved lengths.
- **Native mapping** Cursor keywords map to native cursors. Ordinary document text supports selection by default. A drag may cross a button label without starting there. In flex and grid layouts adjacent bare text forms an anonymous item. Use user-select to enable or suppress selection. With `editor-selectable` revision 1 these values also control editor range selection. Turning selection off still allows typing and caret movement. Other builds diagnose explicit editor rules. Equal-axis overscroll-behavior controls wheel chaining on scroll containers. Auto uses Edge. Contain and none use Contain. Appearance maps to button themes, native checkbox, radio and progress paint, and the single-select indicator. Author paint and accessible semantics are retained.
- **Transform limits** The center-based transform cannot represent arbitrary shear. The separate top-left set_matrix API requires post-layout size and origin handling in Ruvue. Axis-specific wheel chaining, separate edge effects and additional platform cursors such as wait and help are outside this native API. Animation timelines are tracked separately.

## Structural state and generated content

- The four child and type ordinal functions accept An+B, including negative steps and odd/even. The mounted tree supplies `:only-child`, `:only-of-type`, `:empty` and `:has(> :nth-child(An+B))`. These share ten predicate slots with live relations. The forward and reverse child functions accept `of` with up to 64 compound alternatives using element types, classes, static attributes and supported input states. Each mounted sibling counts once even if it matches multiple alternatives. Arbitrary combinator chains inside the filter and whitespace discarded during template normalization remain outside this subset.
- Checkbox mixed state maps to `:indeterminate`. Relative predicates can read hover, active, disabled, focus, focus-visible and focus-within. The argument list of `:has()` supports descendant, child, adjacent and subsequent sibling alternatives. Nested relational arguments inside `:is()`, `:where()` and `:not()` keep their own dependencies and specificity. A single compound nesting parent can also serve as the relative argument in `.outer:has(&)`. Moving focus out of a subtree invalidates dependent ancestor and sibling styles.
- Comma-separated screen queries evaluate each alternative. Print branches are inactive on screen. Host color preference is independent of author color-scheme. Selector feature queries use the selector parser. Device capabilities, forced colors and container dimensions still need dedicated evaluation.
- Layout containers support decorative `::before` and `::after` children with empty content, a single constant string, static `attr(name)` or `none`. This includes a `span` with a non-phrasing child such as an input and no direct non-whitespace text. Generated boxes do not occupy element sibling positions. A simple unconditional content-only rule on a text span or a single anonymous text item is shaped with its sentence. Generated runs contribute to referenced accessible names, including a space at a word boundary, and stay out of DOM text. Independently styled inline pseudo-elements, live payload replacement, counters, control internals, hit testing and accessibility remain limited. Editor placeholders support color and opacity.
- Dimension and inset resets and position-only backgrounds with two lengths are supported. Layered backgrounds and general property inheritance remain partial.
- An explicit ancestor or sibling may precede the nesting subject, as in `[dir=rtl] &` and `.choice:checked ~ &`. A nested source can also carry its state before a sibling combinator.
- Logical alternatives may test their own ancestor paths, including overlapping ancestors. A leading sibling compound inside a branch can use + or ~ with ordinary class, attribute and interaction predicates and one :is() or :where() list of simple compounds. Each alternative must match a single sibling together with the surrounding predicates. Chained sibling sources remain limited. Escaped colons in subject class names are supported.
- Child and descendant :has() queries support structural positions on the related element. Sibling rank counts all mounted element siblings before applying the subject predicate.
- Horizontal writing maps inline-size and block-size, including min/max variants, to the corresponding width and height properties before the cascade. A maximum of none clears the constraint. Vertical writing is not implemented. Size queries in @supports evaluate simple lengths, percentages, zero and sizing keywords. Compound calculations and unverified global keywords retain diagnostics. Single-keyword system font shorthands evaluate false. This does not disable named families in font-family.
- Spacing queries cover gap and its axes (including grid- aliases), physical and horizontal-writing logical margin and padding, inset and the four physical offsets. They validate arity, signs, percentages, fixed lengths, em, rem, zero, global keywords and applicable normal or auto values. Viewport units vw and vh are limited to margins, padding and offsets. Function expressions in spacing queries retain diagnostics. External CSS recovery skips invalid gap and padding shorthands as a whole.
- Nested prefix and sibling selectors retain their subject's guards, interaction state and generated side. Multiple chained sibling combinators remain limited.
- A relative compound inside :has() or a child ordinal's of-list can contain one :is() or :where() list of simple compounds. The surrounding state and the selected alternative must match the same element. :where() contributes no specificity. A child or descendant ordinal can precede or follow that list. At most 64 alternatives are expanded per compound and 64 filters per ordinal. Runtime relation slots still apply. Chained lists, compound paths inside these alternatives and nested :has() are outside this subset.
- In a directly imported sheet, an unresolved variable without a usable fallback still produces a diagnostic. On supported dimensions, physical offsets, background, opacity, color, font, letter spacing, line height, text alignment and text transform, the computed value follows unset. This also applies to a removed cyclic variable. Earlier declarations do not win again. The font size used for em lengths follows the same rule. Invalid arithmetic, an empty replacement of the wrong type and other properties remain separate limitations. Inline styles retain strict errors.
- `:placeholder-shown` matches a supported input or textarea with a placeholder and an empty projected value. Whitespace is a value. This condition can affect the editor, siblings and ancestors. `::placeholder` targets the placeholder paint independently. A disabled attribute test inside a relative selector reads the actual disabled state of the candidate control.
- A label can keep explicit span children alongside an input. Raw mixed sentences around a control still require explicit text children. Horizontal writing supports inset-inline, inset-block and their start/end longhands. Translate and transform-origin can combine percentages and px in one axis, including calc with resolved font units. Viewport-dependent motion lengths remain unsupported.

The `:dir(ltr)` and `:dir(rtl)` selectors follow the nearest HTML direction through ancestors, defaulting to LTR. A bound `:dir` accepts the lowercase strings `ltr` and `rtl`. An absent or empty value restores inheritance. Live `matches()` queries and CSS use the same direction after updates. CSS `direction` changes layout independently. Attribute selectors only inspect the element itself. Automatic content detection and direction predicates inside relative filters remain outside this subset.

Adjacent state pseudo-classes on one subject are conjunctive, including a state added by a nested rule. The pointer regression checks hover, press, release with retained focus and pointer exit. Direction pseudo-classes have class-level specificity.

Relative compounds in `:has()` and filtered child ranks accept `:not()` lists of element names and literal attribute selectors for type, role, dir, lang, id, name, for and popovertarget. Tags and literal attributes are excluded when binding the source. Class names and supported interaction states can also be excluded, with each argument checked separately on the projected node. A compound inside the exclusion list and multi-step relative paths with sibling combinators still produce diagnostics. Literal `popover` on an independent div, text or button box supports `:popover-open` and button invokers. Auto and hint modes require the standard input pipeline for Escape and outside dismissal. Manual mode stays open. Standard input also enables cancellable opening `beforetoggle`, non-cancellable closing and queued `toggle`. Attribute matching only observes attributes present in the compiled template.

Multi-step `:has()` paths may mix child and descendant combinators. Every step checks its own compound, ordinal and remaining path on the same mounted branch. Evaluation runs from the leaf upward. Each link uses one relationship slot and identical suffixes can share slots. The template limit remains ten distinct predicates.

A single parent selector may be referenced inside a nested `:has(&)`, including a class, attribute or supported state after the reference. A `:where()` wrapper keeps zero specificity. For a complex parent the supported form is a descendant search anchored at `:root` with child or descendant links. Arbitrary anchors, multiple parents and sibling links in that path remain outside this subset.

A nested adjacent or subsequent sibling selector retains the shared ancestor path of its source. A single nested `:where(& ...)` can wrap the path, including state and sibling tests. All wrapped compounds have zero specificity. A descendant outside the wrapper keeps its own specificity. Multiple chained sibling tests and pseudo-elements inside the wrapper remain restricted.

Relative :empty and :not(:empty) predicates use projected children and retained text. Generated ::before and ::after boxes do not count. Whitespace discarded by template parsing cannot participate in this test. RVUI v12 relation kinds 0–4 and 15–17 use state bits 18 and 19 for required and forbidden emptiness. Readers that reject these bits need updating for views using these predicates.

Nested suffixes such as `&:not(&:active)` and `&:not(&:first-of-type, &:last-of-type)` can reference same-scope parent selector lists in logical branches. The inner reference retains the parent compound, ancestor path and specificity. Both references use the highest specificity in the parent list. Mixed scopes, generated sides, compact exclusion guards and parent encodings over 4,096 bytes are outside this expansion. Unbound references remain diagnostic.

Semantic aliases of div and span share their layout type’s visible overflow and content-box defaults. Author rules can override both properties.

Nested interaction states can precede compound exclusions and additional class and attribute tests. The backend retains validated literals for CSS after constructing host links, including id, tabindex, role, aria-label, aria-current and supported editor metadata. Role::Selector marks these copies and is never parsed from user input. Binding expressions are excluded. This does not enable focus on arbitrary containers.

A sibling source can depend on one simple descendant or child predicate per alternative, such as `label:has(:checked) + .panel`. Each source must satisfy its own tests and the descendant test on that same projected node. Adjacency resets at the next element, while ~ stays within the parent. Simple static attribute exclusions and a shared ancestor path in a single-branch nested :is() are supported. Multiple dependent tests on one branch remain diagnostic. Readers of these RVUI v12 views must resolve kind 30 dependencies on sibling rows as well as ancestor rows.

A native progress element without a value matches `:indeterminate`. Numeric zero is determinate. This applies to the element and supported ancestor and sibling predicates. Static value and max attributes retain their authored spelling for CSS. Host-generated range attributes and implicit roles do not count as authored attributes. With `appearance:none`, horizontal progress supports `::-webkit-progress-bar` (track), `::-webkit-progress-value`, `::-moz-progress-bar` and `::-ms-fill` (fill). The fill uses the clamped value divided by max (default 1 for missing or nonpositive max). Important dimensions can override automatic sizing. Indeterminate mode hides the numeric fill. Native appearance and indeterminate animation require separate verification.

Solid background and background-color values resolve currentColor from the final text color, including alpha and nested two-stop color-mix() calls. This does not extend the interpolation space list or gradient support. Direct external styles with recovery enabled report unsupported keyframe properties separately and retain other supported channels. Inline keyframes remain strict.

### Attached nesting and mixed dimensions

An adjacent prefix such as `input&` tests the same subject as the parent selector. A space in `input &` changes the relationship to an ancestor. The relation probe checks both direct and nested matches, focus changes and parent-list specificity.

For width, height and their min/max limits, both hosts evaluate a top-level `min()`, `max()` or `clamp()` over linear lengths at the viewport size. Lists allow up to 64 terms. Percentages need a known containing size. A normal auto-width block can pass on a definite width after fixed margins, padding and borders. Intrinsic or constrained bases and a nested comparison that cannot be folded still need a general layout-time evaluator.

Nested `:has(&)` supports a list of parent selectors with the strongest parent specificity. A simple preceding sibling test on the parent can supply the source condition. Sibling sources requiring another dependency stage and recursive `:has()` remain unsupported.

An empty custom property suppresses the fallback in `var()`. An empty result for a supported resettable property in external CSS produces a diagnostic and uses `unset` semantics. Strict styles still reject the invalid result.

Boolean bindings on `aria-invalid`, `aria-expanded`, `aria-disabled`, `aria-hidden`, `aria-pressed`, `aria-required` and `aria-modal` can drive CSS selectors where permitted by the host contract. Presence matches both true and false. Comparisons for the same attribute share one of the eight local class and attribute conditions. Relative selectors can negate these attribute tests. This does not compute constraint validity.

A nested leading `:is()` or `:where()` may contain explicit parent references and independent ancestor paths. An adjacent or general sibling source can be a single negated first/last position, optionally qualified by one class. Child and of-type positions use mounted element order.

### Binding layout values through custom properties

In Rust views, bind an unregistered custom property with a style object such as `:style="{ '--level': level }"`. A descendant can use `padding-inline-start: calc(var(--level, 1) * 24px)`. Each list occurrence reads its own value. Aliases resolve where declared, so a descendant override leaves an inherited alias unchanged.

Bindings accept finite numbers, px lengths and percentages. An empty string removes a binding. Invalid values do not select the `var()` fallback. Sizes, margins, padding, offsets, gaps and numeric flex fields support `calc()`, `min()`, `max()` and `clamp()`. Addition, subtraction and comparisons require matching units. Multiplication needs a number on at least one side and divisors must be nonzero numbers. Dynamic mixtures of percentages and pixels, colors, arbitrary declaration text and registered properties are outside this binding scope. Regenerate both the view and its host for RVUI v12.

### Registered scalar properties

External and embedded styles can register custom properties with @property using a single `<number>`, `<percentage>` or `<angle>` syntax (quoted), a literal initial value of the declared type and an explicit boolean inherits descriptor. Registration precedes cascade. Invalid computed values use inheritance or the registered initial value before other variables read them. Angles normalize to degrees. Other grammars and computed initial values retain diagnostics. Registration does not add animation tracks, gradients or masks.

The computed.py gate checks a checkbox changing inherited percentages and a non-inherited number, including explicit inheritance and rollback. Missing and empty variables in external spacing declarations reset affected axes and retain diagnostics.

### CSS scope boundaries

Use `@scope (.root) to (.limit)` with a single compound per boundary, or `@scope (&)` inside a style rule with one parent selector. The limit excludes itself and its descendants until a new root matches. Use `:scope` to match the root. For equal origin, importance, layer and specificity, the closest live root takes precedence over a farther root or an unscoped rule before source order. A scoped style block on a component still has its own independent boundary.

The computed.py gate covers a checked-state root, a nested child tested through :where(), proximity, exclusion and rollback. This subset does not implement arbitrary nested scope blocks, boundary lists, implicit roots, scoped keyframes or scoped property registrations. A hover media condition can only be inferred for selectors requiring a positive hover state on every alternative. Device capability queries still need host evidence.

### Open controls

`:open` on a native single select follows the same state as the popup. A button with ARIA expanded alone does not match. The open_state.py gate verifies keyboard and pointer activation, Escape, option selection, expanded semantics and exact control bounds on both Rust hosts. This does not imply support for browser top-layer popovers or picker internals.

### Disclosure state

Use a leading summary element and separate body elements in details. Literal open starts expanded. Each instance owns a private boolean and preserves the mounted content when collapsed. Enter, Space and pointer activation change the native expanded state, CSS :open and [open] together. Collapsed content leaves the tab order. The host retains authored tag names.

The disclosure.py scenario checks two independent disclosures, keyboard and pointer actions, focus order and exact geometry. Named groups, repeated rows, a user-provided summary click handler and body children with their own visibility bindings require further work. No default triangle is drawn.

### Basic constraint selectors

`:required` and `:optional` read the HTML requirement flag. `:valid` and `:invalid` evaluate empty required text editors, single ASCII email syntax and required checkboxes from projected values. A disabled or readonly editor matches neither validity state. ARIA required and invalid remain separate accessibility inputs. The constraints.py gate measures the controls and an ancestor using :has() through edits, checkbox activation and clearing on both Rust execution paths and Chrome.

The subset does not implement user-interaction validity states, form-wide submission validation, custom constraints, URL syntax, radio groups or select validity. Do not infer validation support from recognition of a selector alone.

### Software gradient layers

A rectangular panel can paint up to 15 supported gradient images, with empty none slots anywhere. Only the last layer of the background shorthand accepts a color, before or after the image. Clearing background-image preserves that color. The background shorthand resets it when omitted. A two-position color stop counts as two stops and both positions must increase strictly. The color underneath remains visible through transparent stops. A single mask-image or image-only mask applies alpha to the subtree. The existing two-stop circle mask with pixel distances keeps its native path. The additional fields require the software renderer. GPU layer support is not implied.

- Use percentage pairs or center for the center. Ellipses accept two positive percentage radii or farthest-corner. Conic angles start at the top and increase clockwise. The Ruvis field uses normalized axes, so only equal definite width and height are accepted for conic fields. Runtime resizing must preserve the square.
- Use 2–256 stops, with percentages in the unit interval or angles for conic stops. Omitted positions interpolate. Unsupported syntax, repeating gradients, non-increasing positions, hard seams made of coincident stops, rounded layer backgrounds and outer shadows on the same panel retain diagnostics.
- The layers.py gate compares three 96 × 96 regions against Chrome before removal, after removal and after restoration. Both hosts must agree on the whole frame. A channel may differ by at most one level in gradient regions. Removal must match exactly. Use --strict to require exact RGB everywhere in the three regions.

### Computed paint resets

External declarations whose winning value contains a missing or cyclic variable or becomes empty after substitution retain a diagnostic. Supported border shorthands, widths, styles, colors, physical and logical corner radii, and panel shadows reset the affected components. Strict styles remain errors. For full-area gradient layers on rectangular divs the background shorthand accepts scroll and one or two adjacent repeat or no-repeat keywords. Omitting the image or color resets it. This does not implement sized image tiling or fixed and local attachments.

## Pointer hit testing

With a renderer advertising `pointer-events=1`, HTML boxes inherit `pointer-events`. A child can explicitly restore `auto` under `none`. The property leaves keyboard focus and layout unchanged. The supported CSS-wide keywords are `inherit`, `initial` and `unset`. SVG hit regions are outside this subset.

[The hit test](../tools/css-compat/pointer_events.py) compares coordinate clicks and Tab navigation against Chrome before and after a checkbox changes the cascade. Run with a capable renderer via `RUVIS_PATH`, once with the Rust model and again with `--script`.

## Text runs and paragraphs

With `run-styles`, nested spans support font stacks, solid background colors,
underline, overline and line-through. With `run-typography` they also carry
letter spacing, OpenType features and variable axes. An empty binding keeps
its position in the run tables. Available axes and glyphs depend on the font.

`paragraph-style` enables word-spacing lengths, word-break (normal, break-all,
keep-all), overflow-wrap and word-wrap (normal, anywhere, break-word), and
line-break (auto, normal, loose, strict, anywhere). White-space still controls
soft wrapping. Wrapping text defaults to `overflow-wrap: normal`. Long
words can overflow the line unless a break policy allows splitting them.
The renderer uses normal strictness for auto.
`text-language` passes the inherited language to shaping.
`inline-direction` with `inline-context` enables explicit RTL ordering for
block lines made of atomic inline boxes. With `inline-bidi`, atomic children
support isolate, bidi-override and isolate-override with LTR or RTL direction.
This orders boxes only. It does not reorder glyphs within a single text leaf
or enable mixed controls and text. With `run-paragraphs` and `paragraph-style`,
nested spans can specify word spacing and line breaking. Span lang also
requires `text-language`. Unsupported mappings retain diagnostics.

Compare both Rust hosts against Chrome with `tools/css-compat/inline_bidi.py`
and `tools/css-compat/run_paragraphs.py` using the CLI path and `--browser PATH`.
The former checks RGB, the latter counts occupied lines. The optional
`--adjacent` bidi probe includes the neighboring checkbox focus ring.

Regenerate the view and rebuild the host together for IR 35.
Run `python tools/css-compat/text_editor.py target/debug/ruvue.exe target/text --exercise`.
Set RUVIS_PATH and add `--modern` for the extended renderer fixture.
