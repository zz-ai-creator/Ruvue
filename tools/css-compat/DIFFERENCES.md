# CSS compatibility findings

This is a record of observed differences, never an allowlist. Run the [six-library and visual suites](README.md) with the same freshly built CLI. The visual runner must exit unsuccessfully while any comparison fails. Do not change vendor input, sample coordinates, reference styles, thresholds or template tags to hide a mismatch.

## Reproduction snapshot

Windows, Chrome, native Ruvis at scale 1. The six distributions and their variants produced 101 successful check/emit cases. All 11 distribution effect checks passed. 90 of the 101 cases emitted warnings. The daisyUI distribution reported 4,102 unsupported rule or selector branches and 918 declaration recoveries. See [the comparison with the 91-case baseline](WARNINGS.md). These counts include nested syntax and repeated selectors, and do not measure CSS coverage.

The original 38 frames now pass with native signed offsets and nonmodal Tab exit. The separate ordinary text probes use a 2px solid border and inherited normal or 3px letter spacing. Both probes had zero full-frame RGB error and identical border bounds. The measured glyph width grew from 41px to 53px. The Arial fixture cannot establish the effect of a variable font axis.

The [69-case suite](visual-cases.json) also covers system-ui at 400 and 600, an explicit Arial override and a UI sans-serif fallback. The Windows joint run reproduced all four Chrome glyph bounds at zero full-frame MAE. The [Gallery](../../examples/css-gallery/README.md) separately compares 12 immediate and six settled frames. Inspect their row errors for layout defects hidden by the shared background.

### Previous failures, now resolved

| Failed frame | Mean absolute RGB error | Finding |
| --- | ---: | --- |
| Daisy-light-focus | 4.639 | Missing positive outline offset |
| Daisy-dark-focus | 3.530 | Missing positive outline offset |
| Keyboard-light-first | 4.048 | Missing positive outline offset on first control |
| Keyboard-light-next | 4.048 | Missing positive outline offset on second control |
| Boundary-light-focus | 4.639 | Missing positive outline offset |
| Boundary-light-exit | 2.379 | Tab traversal remains on the only control |

## Open findings

1. **Painting and motion.** Individual translation now reaches the native transform. The pressed button uses a 0.5px vertical displacement. Settled frames do not establish transition timing or full shadow fidelity. Text background layers and rounded text borders remain incomplete.
2. **Typography.** Feature and variation settings use Scene typography. Editors do not yet expose these controls.
3. **Color resolution.** The distribution still reports outline-color using currentColor.
4. **Input and selectors.** A nested hover query is restricted to branches requiring a hover state. Primary-device capability detection is unavailable. General relational selectors, unrestricted dynamic attribute matching and arbitrary compound media conditions remain incomplete. Review actual recovery warnings before relying on any component.

## Independent layout and transform probes

[Primitives.rv](Primitives.rv) covers a flex-flow reset, gap aliases and priority, fixed lengths, static math, grid alignment and individual transforms. All three frames must match every RGB pixel. The [native interaction test](interaction_test.rs) separately checks the cursor, selectable text, scroll chaining and progress paint across state changes. Bootstrap, Pico and Pure focus frames improved after zero-width outlines and aliases were mapped. The [saved comparison](../../docs/compatibility/libraries.md) shows Pure buttons on one row and measures Pico focus both immediately and after settling.

## Document cascade and layout

A standalone window inherits from body, which inherits from html. Each has its own cascade, computed font size and custom properties. :root targets html. When document selectors match, a native viewport contains independent html and body boxes around the authored window. Contiguous child combinators retain the last matching parent prefix.

[Document.rv](Document.rv) uses 6rem width and 2em height. An initial 16px root at 125% computes to 20px. Body at 75% then computes to 15px. The original shared cascade rendered 72 by 24px and reversing the source order changed its color. The separate cascades produce the following Chrome and native sizes. All six frames had zero full-frame RGB error on the joint Windows run.

| Probe | Width × height in px | Assertion |
| --- | --- | --- |
| relative, reversed | 120 × 30 | Child color and size are independent of source order across ancestors |
| inherit | 120 × 40 | Explicit inherit reads the computed parent |
| override | 120 × 60 | A 1.5rem window overrides local text size while retaining the root reference |
| reset | 120 × 32 | Initial font size, unset color and explicit custom property inheritance |
| tokens | 144 × 36 | Root font size of 1.5rem uses the initial size. A parent variable reference remains resolved after the child overrides its dependency |

[Canvas.rv](Canvas.rv) adds 11 exact full-frame comparisons at 320 or 240 by 160. They cover root and body colors, transparent and translucent propagation, borders, percentage sizes, rem margins, auto centering, collapsing margins and a media breakpoint. The reference harness starts with zero body margin. The test requires identical target bounds and every RGB pixel to match.

The root box establishes a separate formatting context. With a 10px root margin, 20px body margin and 4px padding the target starts at y=34. Treating the root as an ordinary block child incorrectly collapsed the margins to y=24. The authored window participates in block flow so adjoining body and first child margins can still collapse. Viewport metadata stays on the native window.

Remaining checks include document scrolling, background images and live viewport resizing. The two breakpoint captures use separate launches.

Run standalone probes first, then retain the original six-library sheets, template tags and strict visual assertions. Preserve the [Gallery row findings](../../examples/css-gallery/README.md) for Pure button group layout and Pico first Tab even when all 18 full-frame comparisons meet the threshold. If a failure persists with correct computed styles and layout inputs, send Ruvis a minimal library-independent scene with expected and actual geometry or pixels.

## Standards fixes covered by regression tests

- Parse two weighted color stops, interpolate with premultiplied alpha, handle shorter hue wrap and nested mixes, and defer RGB clipping to the paint boundary. Inputs are no longer restricted to mixing with black or transparent.
- Resolve logical spacing after variable substitution and direction selection. Check RTL, physical overrides, and start/end corner direction.
- Keep declaration runs on either side of nested conditions in source order. Distinguish each run by declaration position during import deduplication. The independent test reproduces the lost flex direction that affected the daisyUI card.
- Verify signed offsets without generating shadows or depending on the parent background. Keep strict CSS diagnostics and external warnings.

For current results see the generated results/summary.json, results/visual/summary.json, comparison.png and each case's native.log. Generated files stay outside version control.
