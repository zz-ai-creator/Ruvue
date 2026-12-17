# Ruvue styles

English · [Chinese (Simplified)](css-lite.zh-CN.md)

[CSS Lite scope for Ruvis](css-scope.md)

## Ruvis styles

The See [Styles.ruvue](../crates/ruvue-backend-ruvis/examples/Styles.ruvue) for dynamic sizes, state selectors, theme inheritance, text overflow, borders, shadows and scrolling. [Layout.ruvue](../crates/ruvue-backend-ruvis/examples/Layout.ruvue) demonstrates class switches. A div defaults to a flex row. Window dimensions use template attributes.

## Frozen Slint style reference

Run `cargo run --locked --bin ruvue -- run examples/layouts/LayoutDemo.ruvue` and narrow the window. The [layout example](../examples/layouts/LayoutDemo.ruvue) uses Slint built-ins and standard controls.

```css
.app { color-scheme: system; min-width: 448px; preferred-width: 600px; }
.options { display: flex; flex-wrap: wrap; gap: 12px 24px; align-items: center; }
.grid { display: grid; padding: 16px; background: var(--palette-control-background); }
.hint { grid-row: 3; grid-column: 1 / span 2; }
```

## Layout selection

Use single class selectors inside `<style scoped>`. Block comments are allowed. Later declarations win in stylesheet order. A plain div becomes Rectangle. A flex div uses HorizontalLayout by default or VerticalLayout for column. Explicit wrapping, reverse directions, cross-axis alignment or separate gaps select FlexboxLayout. CSS flex defaults to no wrapping. Direct native tags keep Slint defaults, including wrapping for FlexboxLayout.

Decorated layouts keep the background, border, radius and outer constraints on a Rectangle. An inner layout owns padding, spacing and alignment.

| CSS Lite | Native mapping |
| --- | --- |
| flex-direction | row, column, row-reverse or column-reverse |
| flex-wrap | nowrap becomes no-wrap. Also wrap and wrap-reverse |
| justify-content, align-content | alignment and cross-axis-line-alignment. Use start, end, center, stretch, space-between, space-around or space-evenly |
| align-items, align-self | cross-axis-alignment and cross-axis-self-alignment. Use start, end, center or stretch. Self alignment also accepts auto. flex-start and flex-end are aliases |
| order | Integer layout-order on a direct box or flex item. Check keyboard order independently |
| gap | One value gives spacing. Two values give row-gap then column-gap, mapped to vertical and horizontal spacing on grid and flexbox |
| padding | One to four values in CSS order, with individual top, right, bottom and left overrides |

## Grid and dimensions

`display: grid` generates GridLayout. Assign grid-row and grid-column to direct children. Missing placement uses Slint defaults. CSS indices start at one. `2 / 5` and `2 / span 3` both start at the second cell and cover three cells. Direct Slint row and col attributes use zero-based indices. Track templates, fr units, negative indices and browser placement algorithms are unsupported.

Use min-, preferred- or max- with width and height. A fixed dimension conflicts with same-axis constraints. The minimum cannot exceed the maximum. CSS lengths accept nonnegative px or zero. Non-window width and height also accept 100%. Horizontal and vertical stretch factors distribute available space under native constraints. Check control minimum sizes at the narrowest width.

## Appearance and themes

Use color, background, border-color, border-radius, border-width, font-size, font-weight and text-align where supported. Text uses native font-weight and horizontal-alignment.

On Window, color-scheme accepts system, light or dark. The default keeps platform behavior. Explicit modes set Palette.color-scheme at initialization. Color properties accept `var(--palette-NAME)` and emit a live Palette binding. Supported names include background, foreground, border and the background/foreground pairs with alternate-, control-, accent- or selection- prefixes.

Palette imports are automatic. See [dynamic styles](reactivity.md#dynamic-styles) for conditional bindings. General custom properties and media queries are outside this subset.
