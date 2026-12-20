# Six-library warning audit

## S0-S3 results at ef68306

All 101 original imports passed check and emit, including 11 emitted-style checks. The 61 cases with warnings account for 2,724 events in 37 diagnostic categories, 380 distinct category and fragment pairs and 56 capability groups. The primary sheets contribute 24 (Pure), 86 (Pico), 51 (Bulma), 61 (Bootstrap), 28 (Tailwind) and 997 (daisyUI). Compared with 92ef8e3, 278 events disappeared and none were added at the tracked locations. Compared with b6dbcfc, 7,316 disappeared and 285 were added.

The table below compares b6dbcfc with ef68306. The largest diagnostic categories remain pseudo-elements (1,119), forced colors (504), relational selectors (426) and pseudo-classes (175). On daisyUI these account for 382, 252, 213 and 47 events respectively. Native select and disclosure open states do not implement popovers. CSS-23 now handles animation inheritance per longhand. The warning counts measure diagnostic frequency across repeated variants, independently of layout and rendering.

### Historical selector and state audit at 92ef8e3

The separate [filter reset probe](filter.py) fails on registry Ruvis 0.2.2 in both hosts. A zero-width transformed button crashes software painting before the first screenshot. Run it separately with the same CLI and `--browser` arguments as the floating-label probe. The reduced warning count does not imply successful rendering.

The original 101 imports passed check and emit. All eleven emitted-style probes passed. Warning-bearing cases fell from 85 to 62. The 47 categories and 9,755 expanded diagnostics became 40 categories and 3,002 diagnostics. The six primary sheets produced 27 (Pure), 87 (Pico), 51 (Bulma), 91 (Bootstrap), 28 (Tailwind) and 1,101 (daisyUI). Counts include repeated files and variants. An accepted selector may have no matching element. These numbers do not measure rendering accuracy.

Filtered ordinals, mounted child positions, independent logical ancestor paths and sibling conditions account for much of the reduction. The remaining 429 category and fragment pairs still share underlying limitations. The largest groups are pseudo-elements (1,119), forced-color queries (504), relational selectors (450), pseudo-classes (373) and logical selectors (76). Newly matched rules also expose isolation resets. No forced-color environment was assumed.

A location-sensitive comparison counts 7,062 removed events and 309 added events. The latter include 176 forced-color queries and 24 keyframe diagnostics. A new warning may describe a child rule previously hidden by a rejected parent. Counts are not a proof that each formerly rejected declaration is applied.

Tailwind's 28 primary events include 21 pseudo-elements (backdrop, file button and browser-specific control parts), two :host selectors, two browser-specific states, two vendor declarations and tab sizing. The primary daisyUI sheet still has 382 pseudo-element, 225 relational, 252 forced-color and 18 logical diagnostics. The relation tests cover actual focus, checked state and reset on supported nodes. Neither test suite implies support for native control parts.

More branches now reach nested conditions and keyframe binding. The 24 newly exposed animation references include `animation:inherit` in aura. The compiler still diagnoses it as an unknown keyframe name. Forced-color diagnostics also increased. Size and single-keyword system font conditions now evaluate the available capabilities. The 60 former feature-query diagnostics disappear because the sampled unsupported values evaluate false. This does not implement stretch sizing or native system-font shorthands. The backend reported 229 events, up from 208. In particular, newly matched Pico rules expose background attachment and scroll behavior resets.

The historical parser labels stop at the first comma. Reading the full media query lists with `audit_warnings.py --media` shows that all 24 remaining print-labeled events are `@media print,(forced-colors:active)`. Together with the 504 single queries, this means 528 events depend on forced colors. The other 52 media events require hover or pointer capabilities, including 27 conditions requiring both. These totals partition the same 580 events, without adding a second count for the combined queries.

A direct external sheet can retain a missing-variable diagnostic even when the invalid computed value now correctly inherits or resets. `computed.py` tests that behavior separately from warning counts. It also checks that a fallback on a cyclic token resolves without producing another warning.

### Reproducible capability breakdown

Run `python tools/css-compat/warning_capabilities.py target/css-gates/imports` from the repository root after the import gate. The same command runs in `verify.py`. Its `capabilities.json` lives in the import output folder. Each entry retains case ID, source hash via the sources table, byte offset, original diagnostic, stage and repetition count. A changed stylesheet or mismatched diagnostic histogram fails the audit. Run `python tools/css-compat/test_warning_capabilities.py` to check long selectors, duplicate locations, UTF-8 offsets and mismatched inputs.

At 92ef8e3, 3,002 events yielded 60 investigation groups. The historical 40 categories use the first matching syntax label. The investigation groups use the complete selector or media prelude and assign one primary capability per event. Multiple missing capabilities can coexist on one branch. This is a prioritization aid. It cannot establish implementation coverage. For example, 540 events involve popover state, 528 involve forced colors and 272 involve file controls. These include repeated variants. The primary daisyUI file contributes 270, 264 and 99 respectively. The primary Tailwind file contributes 13 date-control and four file-control diagnostics.

Four Bootstrap events previously labeled as unsupported height or font now report empty values after substitution. A defined empty variable suppresses the fallback. An empty final value resets supported non-inherited properties or inherits supported inherited properties in external CSS. Strict CSS retains the error. `computed.py` checks the cascade across toggles and the Rust unit test checks height and font family directly.

### Diagnostic changes through ef68306

| Diagnostic | b6dbcfc | ef68306 | Change |
|---|---:|---:|---:|
| `selector/pseudo-element` | 3513 | 1119 | -2394 |
| `parse/@media-forced-colors` | 328 | 504 | +176 |
| `selector/relational` | 1539 | 426 | -1113 |
| `selector/pseudo-class` | 1329 | 175 | -1154 |
| `selector/attribute` | 454 | 72 | -382 |
| `selector/logical` | 1802 | 56 | -1746 |
| `parse/@starting-style` | 36 | 48 | +12 |
| `style/vendor` | 44 | 44 | +0 |
| `value/variable-or-expression` | 33 | 38 | +5 |
| `parse/@container` | 30 | 30 | +0 |
| `parse/@media-hover` | 28 | 28 | +0 |
| `parse/@media-pointer` | 24 | 24 | +0 |
| `parse/@media-print` | 121 | 24 | -97 |
| `style/vertical-align` | 17 | 17 | +0 |
| `style/display` | 14 | 14 | +0 |
| `style/text-box` | 17 | 12 | -5 |
| `style/background` | 11 | 11 | +0 |
| `style/pointer-events` | 11 | 11 | +0 |
| `selector/sibling` | 186 | 10 | -176 |
| `style/scroll-behavior` | 7 | 9 | +2 |
| `style/text-rendering` | 7 | 7 | +0 |
| `style/text-size-adjust` | 6 | 6 | +0 |
| `style/box-shadow` | 6 | 5 | -1 |
| `style/tab-size` | 5 | 5 | +0 |
| `style/isolation` | 2 | 4 | +2 |
| `parse/@-moz-document` | 3 | 3 | +0 |
| `style/-o-tab-size` | 3 | 3 | +0 |
| `style/overflow-wrap` | 3 | 3 | +0 |
| `style/text-underline-offset` | 3 | 3 | +0 |
| `style/gap` | 2 | 2 | +0 |
| `style/touch-action` | 2 | 2 | +0 |
| `style/transition` | 2 | 2 | +0 |
| `style/width` | 2 | 2 | +0 |
| `style/word-wrap` | 2 | 2 | +0 |
| `style/scrollbar-color` | 1 | 1 | +0 |
| `style/text-shadow` | 1 | 1 | +0 |
| `style/word-spacing` | 1 | 1 | +0 |
| `parse/@media-prefers-color-scheme` | 9 | 0 | -9 |
| `parse/@media-width` | 36 | 0 | -36 |
| `parse/@property` | 2 | 0 | -2 |
| `parse/@scope` | 6 | 0 | -6 |
| `parse/@supports` | 57 | 0 | -57 |
| `selector/nested-compound` | 20 | 0 | -20 |
| `selector/other` | 24 | 0 | -24 |
| `style/font` | 2 | 0 | -2 |
| `style/height` | 2 | 0 | -2 |
| `style/unset` | 2 | 0 | -2 |

## S0–S5 audit with registry Ruvis 0.2.2

The original 101 imports pass check and emit, including 11 independent effect assertions. From the 83f8b4e audit, warning-bearing cases move from 88 to 85, groups from 54 to 47 and expanded events from 13,182 to 9,755. Counts include repeated variants. They measure diagnostics, not rendering accuracy. Use the current warning-detail.json under results for byte locations.

| Group | Before | After |
|---|---:|---:|
| Width media | 624 | 36 |
| Color-mix feature query | 540 | 0 |
| Compound nesting | 278 | 20 |
| Attribute selectors | 949 | 454 |
| Logical selectors | 2,435 | 1,802 |
| Relative selectors | 1,755 | 1,539 |
| Sibling selectors | 316 | 186 |
| Variable or expression | 54 | 33 |
| Pseudo-elements | 2,863 | 3,513 |
| Forced colors | 196 | 328 |

The six main sheets in sample order report 32, 227, 256, 268, 32 and 3,789 events. Admitting more rules exposes additional unsupported nodes, notably pseudo-elements and forced colors. Feature queries evaluate their conditions. The paint parser currently rejects Lab interpolation, so a feature guard for that color space selects the fallback. Zero query warnings does not mean support for all color spaces.

An empty custom property is valid. Missing scroll-lock tokens still produce computed-value warnings on the original daisyUI sheet. Scroll timelines, generated boxes and full general relational chains remain outside the tested subset. See [CSS scope](../../docs/css-scope.md).

## Earlier integration

The earlier six-library run has 88 warning cases, 55 categories and 13,283 expanded events. Against the independent document layout baseline of 13,372, the changes remove 36 vendor alias, 28 cursor, 15 user-select, 8 outline and 2 flex-flow events. The document boxes removed three min-width diagnostics from Bulma and three duplicate background-repeat diagnostics from Pico. The latter declaration still produces a warning on the layout primitive. Earlier runs had 14,417 events after the first Ruvis integration and 15,080 before the parser work. Tailwind 5 and 11 each have 34 parser recoveries. Document font rules now reach the native viewport. Three previously unmatched declarations per sheet are now reported (text size adjustment, tab size and tap highlight). The daisyUI distribution has 28 backend warnings. Expanded counts change as nested rules become reachable.

## Earlier parser and inheritance snapshot

This snapshot compares the same 101 imports before and after nested child and descendant matching, nested focus-within, explicit font and color inheritance and independent pixel translation. The input hashes are in samples.json. Case IDs are one-based, with matched templates counted separately. The [case index](warning-cases.json) maps each category to two dictionaries of case ID to event count, before then after. Missing keys mean zero. It is evidence, never an allowlist.

| Measure | Before | After |
|---|---:|---:|
| Cases with warnings | 91 | 90 |
| Nonempty categories | 67 | 66 |
| Distinct case and category pairs | 651 | 637 |
| Expanded diagnostic events | 15080 | 14447 |
| Tailwind 5 and 11, backend warnings per case | 7 | 5 |
| daisyUI 6, skipped rules and branches | 4492 | 4116 |
| daisyUI 6, declaration recoveries | 836 | 901 |
| daisyUI 6, backend warnings | 43 | 40 |

Only case 58 (hero.css) left the warning set. Passing import does not establish style application. Newly visited nested bodies expose more unsupported declarations and pseudo-elements. The totals count repeated source occurrences and variants. The same cause counts once per affected case in the case columns. A case may have several causes.

## P0 findings

- Tailwind 5 and 11 each retained 33 rejected selector branches and one feature query. Font features, variation settings, letter spacing, button appearance and text box borders remain visible in backend diagnostics.
- daisyUI 6 now emits the press translation through the ordinary transform path. The 540 color-mix feature queries require correct feature evaluation. Pseudo-elements, relational and logical selectors, state combinations and conditional declarations still limit theme and interaction coverage.
- At this snapshot the visual suite failed five focus outlines and one keyboard exit. See [the visual record](DIFFERENCES.md). Keep the original comparison thresholds.

## Reading the diagnostics

run.py opts into RUVUE_CSS_TRACE for both commands. audit_warnings.py checks identical check and emit diagnostics, summary totals and byte bounds, then counts emit once. results/warning-detail.json lists category, diagnostic stage, zero-based UTF-8 byte offset and an excerpt for each event. results/warning-groups.json contains the current case index. The legacy option is only for the original single-component logs with a virtual source base.

Parser categories are syntax-based triage. A compound branch with multiple unsupported constructs gets one label according to the ordered patterns in audit_warnings.py. This cannot identify every blocker or count errors inside skipped bodies. Backend categories group rejected declarations by capability. Variable failures can include missing tokens, cycles and invalid expressions. These groups are not independently confirmed bug counts.

| Category | Cases before | Cases after | Events before | Events after | Tailwind 5 after | daisyUI 6 after |
|---|---:|---:|---:|---:|---:|---:|
| `selector/pseudo-class` | 48 | 52 | 1517 | 1543 | 3 | 657 |
| `selector/logical` | 47 | 49 | 2421 | 2591 | 6 | 755 |
| `selector/pseudo-element` | 46 | 51 | 2195 | 2811 | 24 | 979 |
| `selector/nested-combinator` | 38 | 2 | 1886 | 10 | 0 | 5 |
| `selector/attribute` | 34 | 35 | 1911 | 1987 | 0 | 383 |
| `selector/relational` | 33 | 36 | 1587 | 1755 | 0 | 869 |
| `parse/@media-prefers-reduced-motion` | 18 | 23 | 200 | 260 | 0 | 125 |
| `style/vendor` | 17 | 17 | 47 | 47 | 0 | 1 |
| `parse/@keyframes` | 15 | 15 | 39 | 39 | 0 | 13 |
| `parse/@media-forced-colors` | 15 | 17 | 154 | 182 | 0 | 91 |
| `style/cursor` | 15 | 15 | 18 | 18 | 0 | 1 |
| `style/user-select` | 15 | 15 | 15 | 15 | 0 | 1 |
| `selector/sibling` | 14 | 14 | 264 | 312 | 0 | 43 |
| `style/outline` | 14 | 14 | 15 | 15 | 0 | 2 |
| `style/vertical-align` | 14 | 14 | 17 | 17 | 0 | 2 |
| `style/display` | 13 | 13 | 18 | 18 | 0 | 0 |
| `parse/@supports` | 12 | 13 | 141 | 165 | 1 | 80 |
| `value/variable-or-expression` | 12 | 12 | 58 | 58 | 0 | 2 |
| `style/background` | 11 | 11 | 17 | 17 | 0 | 4 |
| `style/text-box` | 11 | 11 | 19 | 19 | 1 | 6 |
| `style/transition` | 11 | 11 | 26 | 26 | 0 | 5 |
| `style/font` | 10 | 10 | 13 | 13 | 0 | 0 |
| `style/text-transform` | 10 | 10 | 10 | 10 | 0 | 0 |
| `parse/@media-print` | 9 | 10 | 85 | 97 | 0 | 18 |
| `parse/@media-width` | 9 | 9 | 624 | 624 | 0 | 0 |
| `selector/nested-compound` | 9 | 11 | 252 | 266 | 0 | 133 |
| `selector/other` | 9 | 9 | 64 | 64 | 0 | 12 |
| `style/border` | 9 | 9 | 12 | 12 | 0 | 1 |
| `style/box-shadow` | 9 | 9 | 15 | 15 | 0 | 1 |
| `style/inherit` | 9 | 3 | 24 | 9 | 0 | 0 |
| `style/padding-left` | 9 | 9 | 9 | 9 | 0 | 0 |
| `style/padding-right` | 9 | 9 | 9 | 9 | 0 | 0 |
| `selector/nesting-only` | 8 | 9 | 516 | 528 | 0 | 264 |
| `parse/@media-prefers-color-scheme` | 6 | 6 | 9 | 9 | 0 | 0 |
| `style/appearance` | 6 | 6 | 9 | 9 | 1 | 1 |
| `style/padding-bottom` | 6 | 6 | 6 | 6 | 0 | 0 |
| `style/padding-top` | 6 | 6 | 6 | 6 | 0 | 0 |
| `parse/animation-reference` | 5 | 8 | 35 | 41 | 0 | 17 |
| `parse/@media-hover` | 4 | 4 | 4 | 4 | 0 | 1 |
| `style/pointer-events` | 4 | 4 | 4 | 4 | 0 | 1 |
| `parse/@-moz-document` | 3 | 3 | 3 | 3 | 0 | 0 |
| `parse/@container` | 3 | 3 | 30 | 30 | 0 | 0 |
| `parse/@media-pointer` | 3 | 3 | 24 | 24 | 0 | 12 |
| `parse/@starting-style` | 3 | 3 | 24 | 24 | 0 | 12 |
| `selector/universal` | 3 | 3 | 105 | 105 | 0 | 0 |
| `style/font-features-or-spacing` | 3 | 3 | 9 | 9 | 3 | 3 |
| `style/height` | 3 | 3 | 6 | 6 | 0 | 0 |
| `style/scroll-behavior` | 3 | 3 | 3 | 3 | 0 | 0 |
| `parse/declaration-or-nested-rule` | 2 | 2 | 34 | 34 | 0 | 0 |
| `style/currentcolor` | 2 | 2 | 2 | 2 | 0 | 1 |
| `style/flex-flow` | 2 | 2 | 2 | 2 | 0 | 0 |
| `style/gap` | 2 | 2 | 2 | 2 | 0 | 1 |
| `style/isolation` | 2 | 2 | 2 | 2 | 0 | 1 |
| `style/touch-action` | 2 | 2 | 2 | 2 | 0 | 1 |
| `style/translate` | 2 | 0 | 2 | 0 | 0 | 0 |
| `style/width` | 2 | 2 | 2 | 2 | 0 | 1 |
| `style/word-wrap` | 2 | 2 | 2 | 2 | 0 | 0 |
| `parse/@property` | 1 | 1 | 2 | 2 | 0 | 2 |
| `parse/@scope` | 1 | 1 | 6 | 6 | 0 | 6 |
| `parse/@supports-color-mix` | 1 | 1 | 540 | 540 | 0 | 540 |
| `style/animation` | 1 | 1 | 1 | 1 | 0 | 1 |
| `style/letter-spacing` | 1 | 1 | 1 | 1 | 0 | 0 |
| `style/scrollbar-color` | 1 | 1 | 1 | 1 | 0 | 1 |
| `style/scrollbar-gutter` | 1 | 1 | 1 | 1 | 0 | 1 |
| `style/text-rendering` | 1 | 1 | 1 | 1 | 0 | 0 |
| `style/text-shadow` | 1 | 1 | 1 | 1 | 0 | 1 |
| `style/word-spacing` | 1 | 1 | 1 | 1 | 0 | 0 |

### Menu shadow state

[menu.py](menu.py) loads the original daisyUI component sheet with a fixed hash. The gate compares both native frames in full and checks all pixels below the button against Chrome at rest, hover, press and release. The shadow disappears during press and returns on release. Run with `--strict` for the additional whole-frame Chrome comparison. That comparison fails on 902 pixels per frame inside the button, including the border and text.

### Generic container focus (CSS-35)

Run [collapse.py](collapse.py) separately with the same arguments as menu.py. Both native modes reject the original focusable div before drawing. Chrome moves focus from the page to the container and then to the following button. The marker covers 0, 1120 and 0 pixels. The 24 removed diagnostics cover selector parsing alone.

### Tab panel visibility

[tabs.py](tabs.py) imports the pinned daisyUI tab.css unchanged. The explicit span fixture checks the marker area (0, 1120, 0 pixels) and asserts full RGB equality in Chrome, rust-view and static-rust for initial, selected and reset states. This tests selection and visibility, not the entire tab component family. Run the same command with `--mixed` for a separate fixture with bare text after a checkbox. Both native paths reject this inline mix with RV9001.

The remaining 14 sibling diagnostics come from Bootstrap selectors using :valid, :invalid or :-webkit-autofill. The final condition is missing even where the sibling combinator is supported. Validator attribute matching does not supply native form validation.

### Progress tracks and fills

[progress.py](progress.py) verifies the original daisyUI progress.css checksum and the byte offset of the external keyframe diagnostic. The gate checks native host equality and compares the background track independently of the browser's foreground mask. Use `--strict` for the full frame. The strict comparison fails on 1,920 pixels. Chrome paints 0, 640 and 1,280 primary pixels at zero, half and full progress. Both native hosts paint zero primary pixels. A separate relation fixture checks value presence, literal attributes and indeterminate matching.

### Input direction and mixed dimensions

`input_direction.py` checks the original daisyUI 5.8.3 input sheet by digest. With a 400 px viewport and RTL attributes, Chrome lays out email at x=24 and text at x=0. Both are 320 px wide. The test checks the complete center scanlines of the fill and requires identical native frames. Use `--strict` to compare every RGB pixel against Chrome. There are 1,348 differing pixels, including 624 on each of two inset shadow lines. The native spread-only inset API lacks offsets. The unsupported declaration still warns.

### Ranked siblings and dropdown re-entry

`relations.py` checks sibling sources with an ordinal, including focus modality and a conditional preceding child. The position refers to the mounted source among all element siblings. A separate dependency carries its result to the adjacent or following targets.

`dropdown.py` verifies the digest of daisyUI 5.8.3 dropdown.css. On both hosts the menu was transparent in all six frames before restoring opacity on display re-entry. The original stylesheet now shows 0, 3200, 3200, 3200, 0 and 3200 fill pixels for initial, hover, press, release, pointer exit and keyboard modality. The complete region below the trigger must match Chrome exactly. Both native frames must match each other in full. Run with `--strict` to include the trigger in the Chrome comparison. Text and button painting there still differ. The test samples settled states and does not establish intermediate timing or support for `@starting-style`.

### Placeholder aliases

The double-colon WebKit and Mozilla spellings account for 78 removed warnings across 26 distinct selectors. The remaining 72 placeholder-related warnings use legacy single-colon control states. Selector acceptance alone does not add a hint to a select control. The native paint test targets an input with an actual placeholder.

`placeholder.py` checks the standard rule and three double-colon aliases through base, focus, typing, clearing and blur. Each host must render each alias identically to the standard spelling, including a competing normal declaration against an important hint color. Chrome runs the WebKit alias directly. The Mozilla and Microsoft probes use the equivalent standard spelling in Chrome. The official Tailwind build is checked separately by SHA-256.

### Root variables and sibling-dependent nesting

`relations.py` checks parent-list specificity and a sibling condition inside a nested root query. A second probe imports the original daisyUI modal.css by digest. The shared model changes the checked state of the zero-size toggle. An inherited empty token list suppresses the fallback on a separate probe button. Its width is 120, 100 and 120 px in Chrome and both hosts. No modal styles are overridden. This tests token propagation only.

With `--modal-focus`, Tab and Space target the original toggle directly. Chrome reaches 100 px on step 4. Both native hosts stay at 120 px with registry Ruvis 0.2.2. Zero-size focus eligibility, fixed positioning, visibility and pointer-event behavior remain separate gaps.

### Boolean ARIA selectors and validator feedback

`relations.py` checks presence, case-insensitive equality, negation, adjacent and subsequent sibling effects and changes to an ancestor when an editor's bound aria-invalid flag changes. `validator.py` loads the original daisyUI validator.css with its digest checked. The error token changes the indicator from blue to red and back. Both hosts must match across the entire frame. Everything below the toggle must match Chrome. The native checkbox differs in the last two frames with `--strict`.

`--hint` also includes the original validator-hint class. All three computed foreground checks pass in both hosts. The normal state still displays text that Chrome hides. The image assertion deliberately fails until visibility is implemented. This does not establish support for form validation or user-valid and user-invalid states.

### Logical subjects and negated sibling ranks

A nested selector starting with `:is()` or `:where()` can reference the parent directly and through alternative descendant paths, then test children with `:has()`. The parser test includes the menu selector from daisyUI. The browser and host tests use checkboxes and ordinary containers to verify both depths, an unrelated subtree and rollback. The original `details` tag is unavailable in the tested host. Parsing its selector does not establish disclosure behavior.

A sibling source can negate a first or last position alone or together with one class. The selector remains false when there is no source sibling. The relation test changes both the class and mounted position and checks adjacent and general sibling matches. This covers the Bootstrap button-group source pattern without modifying the library.

### Text border radii

`text_corners.py` checks four corners on an ordinary text box, compares the outer strips to a panel with the same border and requires identical frames across both native hosts. The `--bound` variant also tests an inline radius against an important logical corner in RTL. Both run in the gates. For the 120 by 48 px boxes with a 4 px solid border, the native and Chrome frames differ at 276, 92 and 276 pixels in the stylesheet test and 276, 0 and 276 in the binding test. Use `--strict` for every full-frame RGB comparison. Asymmetric corners still differ. Neither test assumes a background fill on text. Four remaining background-color diagnostics on text refer to a missing paint path, regardless of the variables in their values.
