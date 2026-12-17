# M10-6 · Joint acceptance record

English · [简体中文](m10-acceptance.zh-CN.md) · [Delivery plan](m10.md)

This round prioritizes keyboard, focus, pointer activation, editing and shared CSS behavior. The reference is Fluent UI React v9.75.0 on Chrome 159.0.8154.59. Measurements cover Windows software rendering and browser comparisons. Independent Ruvis tests, Ruvue cross-engine tests and library pilots have separate gates.

## Coverage and findings

Area | Comparison and result
---|---
Keyboard | 21 library scenarios passed across Button, Input and Select. Select also passed 12 key sequences and six Tab paths. Arrows change the closed value or move the open highlight. On commit, the model updates before change. Tab or Shift+Tab commits and closes while retaining focus. A subsequent press resumes traversal.
Activation | Six pointer paths matched. Movement of 4px or 16px inside and leaving then returning activate once. Releasing outside cancels. Enter activates on press and Space on release. Moving focus cancels a pending Space.
Editing | A committed edit sends one model event. Undo, redo and preedit are covered. Editor styling uses CSS typography, color, direction and padding. Eight locale comparisons passed including the four previously failing RTL fields.
Anchored list | A component opens a modeless list without moving the adjacent action. Outside pointer activation closes it, commits the pending value and activates the outside action exactly once. Toggling the trigger or choosing an option restores trigger focus. The 18-step [scenario](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/overlay.json) runs under QuickJS and V8 at both scales.
Input states | The [field replay](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/fields.json) verifies both Tab directions, read-only selection and clipboard behavior, editing after unlock, placeholder text and color, and invalid input or combobox semantics.
Visual hit testing | Check plain elements separately from controls. CSS tracks the topmost rendered node and its ancestors. Activation remains routed to the eligible control.
Field and menu comparisons | Replayed eight editor sequences, six popup paths, 12 Select key paths and six Tab paths. The 32 field ink comparisons covered three sizes and invalid states across both scales and themes. Maximum start and vertical ink-edge errors were one logical pixel.
CSS | [Shared measurements](css-parity.md) cover 16 layout cases, eight interactive states and four editor ink comparisons. The painted 9px gap matches exactly. Sampled colors match for explicit focus and press styles.
Accessibility | Semantics, accessible values and focus order are asserted. Platform screen readers and real candidate windows require separate checks.

## Reproduction and limits

Follow the [CSS environment setup](css-parity.md) and run `pwsh -File tools/verify.ps1 -WebParity`. See the [key-route fixtures](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/). Paired images, differences and measurements are in target/css-parity. The component library maintains its own reference sequences, versions and failures. Suites overlap and their counts are not additive.

Default focus rings are platform styles. Provide an explicit visible focus treatment for consistent appearance. Pixel equivalence does not extend to system menus, font rasterization, corner antialiasing or untested variants. The three Windows pilot gates passed at 1× and 2×. This covers the pinned Web fixtures, supported interactions and declared tolerances. Real IME candidate placement, assistive technology sessions, additional platforms and the default backend decision require separate validation before adoption.

## Pilot evidence

- The 360 × 200 pilot covers Button, Input and Select across light and dark themes at 1× and 2×. Eleven states per theme and scale compare solid fill and upper and lower edge samples. All control box edges matched. Keyboard focus uses a 2px inset outline without moving the label. Input and Select underlines follow hover, press and focus.
- Entering the input by Tab selects its existing text. The selected background matches #3367d1 on white and #083ca6 on #292929 in both scale runs. Preserve the selection when the background changes.
- The invalid Input prefix previously started 10px too far left. The prefix start now matches at both scales and in both themes. Independently measured prefix, value and suffix ink edges remain within one logical pixel.
- The initial high-contrast comparison failed on a 2× disabled Select edge. Identical browser content produced 169 and 170 on the green channel across frames. The initial evidence remains separate. Continuous stable captures passed all 30 high-contrast cases with exact colors. The pilot and contrast suites recorded 68 browser states, each with five identical frames.
- The menu opens outside normal layout. Commit, dismissal, repeated trigger activation and outside clicks preserve the reference event order. OS menu chrome is outside the comparison. Compare behavior, focus, accessible state and adjacent layout.

## Raster differences

At 1×, both keyboard focus and pointer press produced a single partially covered pixel just outside the lower left corner of Select. In the 360 × 200 fixture the browser painted (15, 142) as #e2edf7 over white and #2d3742 over #292929. Native retained the background. Intersecting the per-channel coverage intervals after 8-bit rounding gives approximately 12% of the focus color in both themes. Straight edges and the two-pixel focus stroke matched. There was no corresponding fringe at 2×. Keep this evidence with the raw difference counts. An unexplained exterior pixel, different solid color or displaced control still fails acceptance.

The grid and scrolling fixture requires Ruvis `7c8fade` or later. Inset outlines require Scene::set_inset_outline. The full visual suite also needs selection compositing. Both are absent from that revision.

## M10-7 follow-up

- Earlier pilot results retain their original scope. The new full-frame gate still fails. See [CSS comparisons](css-parity.md).
- Edge color, overflow and hit samples match. A one-level blue difference remains at border joins. Explicit rounded clips constrain both axes.
- Both H glyphs have half-open bottom edges of 35 at 1× and 70 at 2×. Glyph rasterization still differs by 203 and 399 pixels. A separate 100×60 panel with a 12px radius differs by 76 and 160 pixels respectively.
- Floats participate in block layout. Text wrapping around floats requires per-line available intervals. Text measurement currently receives a single rectangle. System menu pixels, real IMEs and screen readers require separate validation.
- Label forwarding requires Ruvis `set_label_target`. Independent borders and overflow require `set_border_colors` and `set_overflow_visible`.

### DirectWrite and premultiplied coverage retest

All 14 Chrome 159 GaneshGL references had five stable frames each. With DirectWrite and premultiplied coverage, Baseline and Rounded reached zero full-frame RGB differences at both scales. Edges retained 1 / 2 differing pixels. FloatText fell to 3451 / 11684 differing pixels starting at physical row 45 / 89. The full-frame gate remains open. Earlier software diagnostics apply to the earlier native build only.

With per-line layout, [FloatText](../crates/ruvue-backend-ruvis/tests/fixtures/parity/FloatText.ruvue) occupies a 200×100 text box at (0, 0). All five full frames at each scale match Chrome. Rounded and Baseline remain exact. Each of the four Edges states still differs by 1 / 2 pixels.

Ruvis `a72852e` provides label forwarding, per-axis overflow and per-edge colors. It builds the Checked and FloatText fixtures. Reproducing the full results above also requires subsequent changes to Switch keyboard handling, Windows DirectWrite rendering, rounded corner coverage and per-line float layout.

### Group controls and text layout

Use a Ruvis checkout with `set_tab_stop`, `layout_bounds`, `CheckboxMixed`, `RadioGroup`, `TabList`, `Tab` and `ProgressBar`. Run the following from the repository root.

```sh
cargo test --locked -p ruvue-cli --no-default-features --test ruvis web_keyboard_and_pointer_routes -- --ignored
```

The [context scenario](../crates/ruvue-backend-ruvis/tests/fixtures/context/context.json) checks registration and cleanup, provider shadowing and keyed reuse. The [group scenario](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/groups.json) checks sequential entry, focus versus selection, disabled items, mixed state and progress values. Both run on QuickJS and V8 at 1× and 2×.

The [text row](../crates/ruvue-backend-ruvis/tests/fixtures/parity/InlineWidths.ruvue) matched Chrome on all eight logical boxes across the two scales. Five independent frames were stable per scale. The final right edge was 138.796875 CSS px. Painted bounds remain device-pixel aligned.

### Menu and disclosure acceptance

Use a Ruvis checkout with independent anchored overlays, modality-preserving focus, accessible relationships, box shadow layers, a virtual clock and reversible height transitions. Run the keyboard route test above. For theme coverage run the same scenarios with `ruvue test <entry> --backend ruvis --scenario <file> --engine quickjs --theme light --scale 1 --json`. Repeat for V8, dark and 2×.

| Entry | Scenario | Required evidence |
|---|---|---|
| [Menu](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Menu.ruvue) | [menu.json](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/menu.json) | Trigger state, live ID relation, independent width, zero gap, keyboard and pointer focus, disabled commands, checkable items, exit and restoration |
| [Array model](../crates/ruvue-backend-ruvis/tests/fixtures/array-model/App.ruvue) | [arrays.json](../crates/ruvue-backend-ruvis/tests/fixtures/array-model/arrays.json) | Child and parent writes, named models, absence, defaults, ordered event snapshots |
| [Disclosure](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Disclosure.ruvue) | [disclosure.json](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/disclosure.json) | Intrinsic target, intermediate sizes, reversal, focus, late content and delayed start |

For the React comparison retain menu surface and shadow samples, button ink bounds, state transitions and emitted events separately. Evaluate single and multiple accordion headers in both enabled and disabled states. A successful interaction trace cannot clear an image difference.

The disclosure fixture closes a 120px panel starting at y = 32 with `cubic-bezier(0.8,0,0.2,1)`. At 50 and 150 ms the following control has logical y coordinates of approximately 146.28 and 37.72. The untransformed painted edges snap to 146 and 38 logical pixels before device scaling. The scenario checks these painted edges with zero tolerance.

### Focus at the window boundary

Open a menu from the keyboard, then press Shift+Tab on the first item. The popup closes and reverse traversal resumes relative to its owner. With a preceding button, focus lands on that button. When the trigger is the first sequential stop, a native window wraps to its last stop. Chrome moves focus outside the document. Keep this case separate in browser comparisons and retain the original assertion. Verify actual window focus with assistive technology on each target platform.

### Composition and field relationships

Run the earlier `ruvue test` command from `crates/ruvue-backend-ruvis/tests/fixtures` for QuickJS and V8, light and dark, at 1× and 2×. Resolve each scenario relative to its entry directory.

| Entry | Scenario | Evidence |
|---|---|---|
| [Controlled models](../crates/ruvue-backend-ruvis/tests/fixtures/controlled/App.ruvue) | `states.json` | Accepted and rejected proposals, local state, edits, attributes and event order |
| [Submenus](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Submenu.ruvue) | `submenu.json` | Anchor placement, single-level return, chain exit, focus and close order |
| [Fields](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/FieldRefs.ruvue) | `field-refs.json` | Names, description order, unmounts, required and invalid states |

Place a `dialog popover="auto"` immediately after its `aria-haspopup="menu"` item. Arrow keys follow text direction. Side placement prefers the right and flips at viewport edges. Clear nested models when closing the parent from script. Native Tab and outside dismissal send close events from inner to outer. Check custom icon ink bounds, checked states after declined proposals and event payloads independently in the component library. Verify screen readers separately from semantic snapshots.

Verify focus and paint in the same frame. After opening a submenu, assert that the child gains its focus style and the parent returns to its normal style without moving the pointer or advancing time. In the component comparison, open the submenu twice per theme and scale. Sample the outside, edge and fill of the parent and first child. All 96 samples across both engines matched exactly. Whole images still differ. Keep full-image checks independent.
