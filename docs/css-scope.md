# CSS Lite scope for Ruvis

English · [Chinese (Simplified)](css-scope.zh-CN.md)

Ruvue implements the following P0 through P2 subsets for Ruvis.

## Basic syntax

Area | Accepted subset | Boundary
---|---|---
Selectors | `.class`, `class="a b"`, `:class="{ dark: dark }"` | Later matching declarations win in stylesheet order. No combinators.
Variables | `--name`, `var(--name)` | Inherited with nested references and fallbacks.
Sizing | `width`, `height`, `min/max-width`, `min/max-height` | Non-root nodes. Logical px, 0, %, auto. Window size uses attributes.
Spacing | `padding`, `margin`, `gap`, `row-gap`, `column-gap` | Nonnegative px, 0 or %. Physical side longhands for padding and margin. One or two gap values.
Placement | `position: relative/absolute`, `top/right/bottom/left`, `aspect-ratio` | Physical offsets.
Flex | `display: flex`, `flex-direction`, `flex-wrap`, `flex-grow`, `flex-shrink`, `flex-basis` | Row by default.
Alignment | `align-items`, `align-self`, `align-content`, `justify-content` | start, end, center, stretch, flex-start, flex-end. Content also accepts space-between, space-around, space-evenly.
Grid | `grid-template-columns/rows`, `grid-auto-flow`, `grid-row/column` | Explicit px, %, auto, fr, simple minmax(), positive lines and spans. Row or column flow.
Paint | `background`, `background-color`, `border-radius` | Hex, named colors, rgb() and rgba(). Uniform or per-corner radii in px, no implied child clipping.
Text | `color`, `font-size`, `font-weight` | Inherited RGB, pixel size and integer weight 1–1000.
Motion | `transition: background-color 160ms` | Comma-separated transitions with durations in ms or s.

## P0 · Layout and bindings

The [gallery](../crates/ruvue-backend-ruvis/examples/Styles.ruvue) uses Ruvis `native-style` revision 1. CSS is compiled before startup. The runtime selects precompiled variants by parent style, class switches, control state and appearance.

- `gap` accepts row then column. `inset`, `margin` and `padding` accept one to four values in CSS order. Negative px and percentages apply only to margins and offsets. Later longhands override expanded shorthands.
- `flex` accepts `none`, `initial`, `auto` or one to three components. Grid supports `justify-items`, `justify-self` and `repeat(n, track)` with one track per repeat and up to 256 expanded tracks per axis.
- `display: none` retains mounted state while hiding non-root subtrees. `v-if` removes instances. `overflow: hidden` clips and `overflow-y: auto` enables vertical scrolling. Ruvis clips children to ancestor boxes by default.

### Dynamic classes and inline style

- `:class="['meter', { active }]"` supports literal names, object shorthand, arrays and conditional expressions with statically known class names in both branches. Declare the classes in scoped CSS. Stylesheet order determines precedence.
- `:style="[{ width: '80px', flexGrow: 0 }, { width: n + 'px', backgroundColor: tint }]"` accepts objects with static keys, shorthand and arrays. Later objects override the same key. Duplicate keys in one object are errors. Use `flexGrow` or quoted `'flex-grow'`. Keep hyphenated names in CSS. An empty string or null expression restores the stylesheet value.
- Supported properties cover dimensions and their limits, physical offsets, uniform padding, margin, gap, flex grow/shrink/basis, panel background and inherited text color. Use #RGB, #RRGGBB, #RRGGBBAA or transparent.
- Prefer explicit px or percentage strings. Existing numeric length bindings still use logical pixels. Migrate length expressions to include units first. Keep flex-grow and flex-shrink unitless. Nonzero lengths in static CSS require units.

## P1 · Paint, text and interaction

- Use `transparent` or `#RRGGBBAA` for alpha. Panels accept `border: 1px solid #abc`, `border-color`, one to four clockwise radii starting at top left, individual corner longhands and one outer `box-shadow: x y blur [spread] color` in px. Use `none` to clear the shadow.
- Text inherits a comma-separated `font-family` list, positive px `line-height`, `text-align` (left, center, right) and `white-space` (normal, nowrap). Apply `text-overflow: ellipsis` to a single-line Text node. Wrapping and ellipsis cannot be combined.
- Use one of `:hover`, `:active`, `:focus-visible` or `:disabled` after a class on a control. Disable with `disabled` or `:disabled="locked"`. State rules outrank plain classes. Source order breaks ties. Inline bindings apply last.
- `color-scheme: light dark` follows the desktop. Override with `light` or `dark` on a subtree. Use `light-dark(#fff, #123)` for two literal colors on background, foreground or border color. Whole-value `var(--name, fallback)` resolves inherited tokens and local overrides. Cycles fail when referenced.

Both `light dark` and `dark light` honor an explicit desktop preference. `normal` uses the host appearance. The older `system` spelling still parses.

```sh
ruvue preview crates/ruvue-backend-ruvis/examples/Styles.ruvue --backend ruvis
ruvue test crates/ruvue-backend-ruvis/examples/Styles.ruvue --backend ruvis --scenario crates/ruvue-backend-ruvis/examples/styles.json --json
```

## P2 · Composition and responsive layout

The [responsive example](../crates/ruvue-backend-ruvis/examples/Responsive.ruvue) uses [cssparser](https://docs.rs/cssparser/) for stylesheets, rules and declarations and [cssparser-color](https://docs.rs/cssparser-color/) for colors at compile time. Ruvue checks supported values and emits Ruvis parameters. The runtime selects compiled variants and evaluates dimensions. Dynamic `:style` bindings retain the narrower value set above.

- Window defaults to a column and ordinary flex containers to a row. `flex: 1` expands to `1 1 0%`. Text defaults to 22 logical pixels. The root font size determines `rem` with an initial reference of 16 pixels. Children inherit custom properties with references resolved at the declaring level.
- `calc()` supports like-unit sums and differences, scalar multiplication and division, and parentheses. Dimensions, limits and offsets accept `vw` and `vh`. Mixing percentages with other lengths requires a known parent content size derived from declared dimensions and fixed padding. Subsequent flex redistribution and bound parent sizes are outside that calculation.
- Use up to 32 distinct integer pixel thresholds with inclusive `@media (min-width: 600px)` and `max-width` rules. Nesting is unsupported.
- Use group `opacity`, integer sibling `z-index` and horizontal or vertical two-color `linear-gradient()`. Write transforms in the order `translateX(8px) rotate(5deg) scale(0.9)`. Each stage is optional. Translation also accepts translate or translateY. Centered transforms use inverse hit testing.
- `transition` supports opaque RGB panel background-color and Text color, opacity and transform. Keyframes, external stylesheets and browser document flow remain outside this subset.

## Acceptance

For each addition, test valid and invalid source, inspect `tree` at widths 640 and 840, compare `render` at 1× and 2× and replay relevant `test` interactions. For dynamic values compare QuickJS and V8 final states. Reject unsupported combinations explicitly.
