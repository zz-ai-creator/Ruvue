# CSS Lite scope for Ruvis

English · [Chinese (Simplified)](css-scope.zh-CN.md)

Ruvue implements P0 and P1 for the Ruvis backend. P2 remains planned.

## Basic syntax

Area | Accepted subset | Boundary
---|---|---
Selectors | `.class`, `class="a b"`, `:class="{ dark: dark }"` | Later matching declarations win in stylesheet order. No combinators.
Variables | `--name`, `var(--name)` | Inherited, whole values only.
Sizing | `width`, `height`, `min/max-width`, `min/max-height` | Non-root nodes. Logical px, 0, %, auto. Window size uses attributes.
Spacing | `padding`, `margin`, `gap`, `row-gap`, `column-gap` | Nonnegative px, 0 or %. Physical side longhands for padding and margin. One or two gap values.
Placement | `position: relative/absolute`, `top/right/bottom/left`, `aspect-ratio` | Physical offsets.
Flex | `display: flex`, `flex-direction`, `flex-wrap`, `flex-grow`, `flex-shrink`, `flex-basis` | Row by default.
Alignment | `align-items`, `align-self`, `align-content`, `justify-content` | start, end, center, stretch, flex-start, flex-end. Content also accepts space-between, space-around, space-evenly.
Grid | `grid-template-columns/rows`, `grid-auto-flow`, `grid-row/column` | Explicit px, %, auto, fr, simple minmax(), positive lines and spans. Row or column flow.
Paint | `background`, `background-color`, `border-radius` | Solid #RGB or #RRGGBB on panels. Uniform or per-corner radii in px, no implied child clipping.
Text | `color`, `font-size`, `font-weight` | Inherited RGB, pixel size and integer weight 1–1000.
Motion | `transition: background-color 160ms` | One panel background transition, positive integer milliseconds.

## P0 · Layout and bindings

The [gallery](../crates/ruvue-backend-ruvis/examples/Styles.ruvue) uses Ruvis `native-style` revision 1. CSS is compiled before startup. The runtime selects precompiled variants by parent style, class switches, control state and appearance.

- `gap` accepts row then column. `inset`, `margin` and `padding` accept one to four values in CSS order. Negative px and percentages apply only to margins and offsets. Later longhands override expanded shorthands.
- `flex` accepts `none`, `auto` or three explicit values. Grid supports `justify-items`, `justify-self` and `repeat(n, track)` with one track per repeat and up to 256 expanded tracks per axis.
- `display: none` retains mounted state while hiding non-root subtrees. `v-if` removes instances. `overflow: hidden` clips and `overflow-y: auto` enables vertical scrolling. Ruvis clips children to ancestor boxes by default.
- `:style="{ width: progress }"` accepts fixed keys for width, height, their min/max constraints, physical offsets, uniform padding, margin, gap and flex grow/shrink/basis. Bind a scalar field or row field. Use quoted hyphenated keys. Lengths accept numbers in logical px or strings with px or %. Grow and shrink are unitless. Empty strings restore the class value. Invalid runtime values fail before scene updates. Use class switches for paint and text variants.

## P1 · Paint, text and interaction

- Use `transparent` or `#RRGGBBAA` for alpha. Panels accept `border: 1px solid #abc`, `border-color`, one to four clockwise radii starting at top left, individual corner longhands and one outer `box-shadow: x y blur [spread] color` in px. Use `none` to clear the shadow.
- Text inherits a comma-separated `font-family` list, positive px `line-height`, `text-align` (left, center, right) and `white-space` (normal, nowrap). Apply `text-overflow: ellipsis` to a single-line Text node. Wrapping and ellipsis cannot be combined.
- Use one of `:hover`, `:active`, `:focus-visible` or `:disabled` after a class on a control. Disable with `disabled="true"` or `:disabled="locked"`. State rules outrank plain classes. Source order breaks ties. Inline bindings apply last.
- `color-scheme: system` follows the desktop. Override with `light` or `dark` on a subtree. Use `light-dark(#fff, #123)` for two literal colors on background, foreground or border color. Whole-value `var(--name, fallback)` resolves inherited tokens and local overrides. Cycles fail when referenced.

```sh
ruvue preview crates/ruvue-backend-ruvis/examples/Styles.ruvue --backend ruvis
ruvue test crates/ruvue-backend-ruvis/examples/Styles.ruvue --backend ruvis --scenario crates/ruvue-backend-ruvis/examples/styles.json --json
```

## P2 · Composition and responsive layout

Evaluate group `opacity`, linear gradients, `z-index`, translate/scale/rotate, transitions for color, opacity and transforms, viewport units and width breakpoints. Require visual stacking and inverse hit testing to agree. Defer browser document flow, floats, arbitrary selectors, external stylesheets, unrestricted CSS functions and keyframes.

## Acceptance

For each addition, test valid and invalid source, inspect `tree` at widths 640 and 840, compare `render` at 1× and 2× and replay relevant `test` interactions. For dynamic values compare QuickJS and V8 final states. Reject unsupported combinations explicitly. Include P0 and P1 in M9-9.
