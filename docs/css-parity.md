# CSS Lite box comparison

English · [简体中文](css-parity.zh-CN.md) · [M10](m10.md)

Run from the repository root with Python 3.12, installed Chrome, a Ruvis development checkout and the CLI built from this revision. Use a virtual environment for the Python packages. Set `RUVIS_PATH` if Ruvis is outside the standard sibling directory. Pass the CLI executable path in place of `ruvue` if necessary.

```sh
python -m pip install playwright==1.66.0 Pillow==12.2.0
python tools/css-parity.py --cli ruvue --channel chrome
```

For Microsoft Edge use `--channel msedge`. For Playwright Chromium run `python -m playwright install chromium` and use `--channel chromium`. The browser loads only inline fixture content. The [runner](../tools/css-parity.py) renders [Boxes.ruvue](../crates/ruvue-backend-ruvis/tests/fixtures/parity/Boxes.ruvue) twice. Chromium receives the same element tree and scoped rules with `window` mapped to main, viewport dimensions, zero body margin and border-box sizing. Both hosts receive the same direction, theme and viewport. This fixture covers explicit flex and grid geometry, padding, borders, rem, calc, tokens, media queries and solid colors. It excludes fonts, controls and input behavior.

Use `pwsh -File tools/verify.ps1 -WebParity` with PowerShell 7 to run workspace checks, native CLI integration tests and Web comparisons together. This requires QuickJS, V8 and a desktop session.

## Acceptance

- Use 320 and 640 logical pixels of width by 280 high, scales 1× and 2×, light and dark, LTR and RTL. Compare all 11 labels in each case.
- Allow up to one logical pixel per position and size. Require the exact painted edges and width of the 9px gap. Require exact resolved backgrounds, solid leaf centers and top border midpoint. The script exits nonzero on failure.
- Inspect `target/css-parity/report.json` and the paired PNGs and absolute RGB differences in the same folder. Gap edges are half-open physical pixel intervals. The raw number of changed pixels includes curved corner antialiasing and edge snapping and is reported separately. No reference image is checked in.

## Measurements

All 176 boxes across 16 cases passed against Chrome 159.0.8154.59. Maximum geometry delta was 0.5 logical pixels at both scales. Solid samples matched exactly. Outward rounding previously reduced a 9px gap to 8px at 1×. Ruvis corrected snapping of shared layout edges without changing component spacing. The painted gap matches at [156, 165) and [312, 330) for width 320 and [316, 325) and [632, 650) for width 640. Raw differences of 16 to 48 pixels per image remain. Review corner antialiasing separately from layout.

## Controls and editors

[Editor.ruvue](../crates/ruvue-backend-ruvis/tests/fixtures/parity/Editor.ruvue) supplies the CSS for both renderers at 240 × 120 with Segoe UI 14px/20px, weight 600 and 8px horizontal padding. Compare keyboard focus, pressing the already focused target, and pressing from a different target separately. The test supplies its own visible focus border. Platform outlines are independent.

- All eight cases across rest and interaction states passed at 1× and 2×. Require exact fill and border samples for the field and button. Check that editing remains undoable after a color change.
- Compare HHHH at both scales in both directions. Threshold luminance at 128 and allow one logical pixel per ink edge. All four cases passed. Chrome and the native field both painted rows [28, 38). RTL horizontal ink bounds match at [179, 218) at both scales. These are editor ink bounds, distinct from a baseline metric.

The report includes controls and editors. These tests cover explicit CSS subsets. Platform widgets, native menus and real IME candidate windows need independent checks.

## Ancestor interaction and opacity

[Within.ruvue](../crates/ruvue-backend-ruvis/tests/fixtures/parity/Within.ruvue) checks rest, hover, press, focus with hover, focus alone and blur at 1× and 2×. The input is nested two levels below the group. An unrelated sibling sharing the bar class stays unchanged during group interaction. Directly hover, press and release that non-interactive sibling to verify independent CSS hit testing. Every sample must equal Chromium exactly.

The same fixture samples 0.7 opacity over light, dark and high-contrast surfaces. The first column uses a single fill and the second combines a fill and a border. Chrome produces #e9e9e9 and #3a3a3a in both columns. Over black, #3ff23f produces #2ca92c for a single fill and #2caa2c for the composite. A one-level difference fails this check.

## Reference stability

Wait for loaded fonts, idle animations and stable layout over consecutive animation frames. Capture five full frames for each state with the caret hidden. Compare adjacent RGB images before accepting the reference. Any changed pixel aborts the check. Never choose a frame by its distance to the native image.

Each run records frame hashes, images, changed bounds and differences under `target/css-parity/references/`. The top-level report starts as incomplete. Only a completed comparison may report success. The [negative test](../tools/test_css_parity.py) changes the background continuously and requires rejection.

The matrix contains 60 references and 300 captures. It includes 16 layouts, eight control states, four editor ink samples, 18 ancestor or ordinary element interactions and four [vector](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Vector.ruvue) cases. Vector checks compare ink bounds and the inherited or hover color.

The controls fixture checks both rows of a two-pixel inset focus outline and the adjacent fill on all four sides at 1× and 2×. A visible custom outline replaces the system ring. The same label remains centered in the same box.

Eight [Edges](../crates/ruvue-backend-ruvis/tests/fixtures/parity/Edges.ruvue) references check individual border colors, single-axis overflow and pointer hits. Two [Baseline](../crates/ruvue-backend-ruvis/tests/fixtures/parity/Baseline.ruvue) references compare the exact bottom ink edges of H at 14px and 32px in the same row.

Edges also compares full RGB frames exactly and saves difference images. One pixel at 1× and two at 2× differ by one blue level at a border join in each state. This check fails even when all point samples match.

## Full-frame regression

Each case retains five stable Chrome originals, a native image, absolute per-frame differences and raster.json. Any channel difference in any frame fails. The second command isolates software rasterization and cannot replace the default reference.

```sh
python tools/raster-parity.py --cli "$RUVUE"
python tools/raster-parity.py --cli "$RUVUE" --software-diagnostic
```

Chrome 159 used GaneshGL with ANGLE D3D11 by default. Values count differing pixels per frame at 1× / 2×. Each of 14 states was stable over five frames on both paths.

| Fixture | Chrome GPU | Chrome software |
| --- | --- | --- |
| Edges | 1 / 2 | 0 / 0 |
| Rounded | 0 / 8 | 79 / 182 |
| Baseline | 203 / 399 | 203 / 399 |
| FloatText | 4600 / 14170 | 4600 / 14170 |

CDP and native glyph records both identify SegoeUI at weight 400. Baseline ink bottoms match but coverage differs. FloatText places a 60×40 left float in a 200px block with 20px lines. Browser line starts are 60, 60, 0, 0 and 0. Native text measurement currently receives one rectangle.

### DirectWrite and premultiplied coverage retest

All 14 Chrome 159 GaneshGL references had five stable frames each. With DirectWrite and premultiplied coverage, Baseline and Rounded reached zero full-frame RGB differences at both scales. Edges retained 1 / 2 differing pixels. FloatText fell to 3451 / 11684 differing pixels starting at physical row 45 / 89. The full-frame gate remains open. Earlier software diagnostics apply to the earlier native build only.

With per-line layout, [FloatText](../crates/ruvue-backend-ruvis/tests/fixtures/parity/FloatText.ruvue) occupies a 200×100 text box at (0, 0). All five full frames at each scale match Chrome. Rounded and Baseline remain exact. Each of the four Edges states still differs by 1 / 2 pixels.
