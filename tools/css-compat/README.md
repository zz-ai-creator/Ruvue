# External CSS regression suite

Use the [CSS batch runner](batch/README.md) for focused development. The complete suite below retains both independent execution paths and release checks.

## Measuring repeated Rust builds

From the repository root, with the same release CLI, pinned renderer and per-worktree Cargo and host caches as the desktop gate, run

```sh
python tools/css-compat/measure_static.py target/release/ruvue.exe --browser "<path to Chrome>"
```

This runs text_case, orientation, media-logic, viewport_axes and states once for preparation and three more times with warm caches. It keeps their Chrome checks, independent initial mounts, live resize, two rejected scenarios, drawer subtest and distinct native execution paths. Each static input gets a bounded, stable directory under its fixture. Development uses the original model entry. Every run writes the current inputs and invokes both real hosts. Keep one writer per worktree. The first run can still compile each static program and needs additional disk space.

For the independent relations gate, append `--relations` to the command above. This selects only relations. It runs the same 32 scenarios on both execution paths, including the QuickJS case, theme overrides, the original modal stylesheet and 27 Chrome comparisons. The 19 Rust templates use distinct static entries. Identical inline Rust models share a development entry named after the first matching scenario in inventory order. The optional `relations.py --modal-focus` probe has a separate static entry and retains its original assertions.

To test invalidation separately, run the same command with `--relations --check-edits`. After timing, the check overwrites a single test entry with checked, filtered, alternatives, checked and checked again. It verifies both hosts, including a template-only edit, a model change, restoration and an unchanged rerun. These deliberate rebuilds are excluded from the warm measurement and recorded in edits.json.

Inspect `target/css-static/<run>/summary.json` and the numbered logs. A warm compilation, non-fresh Cargo report, missing execution or workload change fails the measurement. This focused check does not replace the 122-group desktop gate.

Full runs record per-command wall time and exit status in target/css-gates/timings.jsonl, with individual NativeHosts calls in `<label>.hosts.jsonl`. Set RUVUE_CSS_TRACE_RUST=1 for the same rustc tracing during a full run. Tracing requires an unset RUSTC_WRAPPER. The trace counts non-probe rustc invocations and --emit=link requests, with generated app crates counted separately. These are compiler requests, not elapsed linker time. A null rustc field means tracing was disabled.

## Full regression

[CSS Gallery](../../examples/css-gallery/README.md) adds six independent showcase pages and twelve immediate and six settled comparisons outside the focused regression suite.

Run from the repository root with Cargo, Python 3, Node.js and npm. Use the executable Cargo just built. Adjust its suffix and target directory for your platform.

```sh
cargo test -p ruvue-compiler -p ruvue-backend-ruvis
cargo build -p ruvue-cli
cd tools/css-compat
npm ci
npx --no-install @tailwindcss/cli -i tw.css -o output.css
npx --no-install @tailwindcss/cli -i tw.css -o output.min.css --minify
npx --no-install @tailwindcss/cli -i responsive.css -o output-responsive.css
npx --no-install @tailwindcss/cli -i gallery.css -o output-gallery.css --minify
python run.py ../../target/debug/ruvue
```

On Windows use `../../target/debug/ruvue.exe`. Run the Cargo tests on parser and backend changes. Run the full npm suite when changing CSS handling or updating the fixture versions. Generated assets and logs are ignored.

## Combined regression run

After the build and fixture setup above, use a Python environment with Pillow and Playwright. Run this command from the repository root, supplying a Chrome executable.

```sh
python tools/css-compat/verify.py target/debug/ruvue --browser /path/to/chrome
```

On Windows use the executable with the .exe suffix. The runner uses one CLI, checks its SHA-256 again at the end and runs the compiler and backend test packages including integration tests. It runs all 101 import cases, the focused Chrome comparisons, Gallery, generated and development host scenarios, native interaction tests and the motion release probe. The test scripts share output directories. Run one suite per worktree.

The focused host-pair probes use [native_hosts.py](native_hosts.py). For fixtures with a Rust model the two executions must report `rust-view` and `static-rust`. The second uses `--release` because setting `RUVUE_DEV_HOST=off` alone still runs a Rust view in development. Script-free fixtures must report `shared` and `compiled`. The runner checks that the executable paths differ for each pair. Expect additional Cargo builds on a cold cache.

The [filter reset probe](filter.py) runs separately because registry Ruvis 0.2.2 crashes on a transformed zero-width button. Use `python tools/css-compat/filter.py <cli> --browser <chrome> --out <directory>`. For candidate runs set `RUVIS_PATH` to the candidate and use a separate `RUVUE_CACHE_DIR` and output directory. The probe checks the original sheet digest, visibility of the author paint and exact agreement between the two native RGB images. It reports the changed-pixel count, largest channel difference and bounding box against Chrome for each frame. These metrics do not certify pixel parity with Chrome.

Logs and a success-only summary go under `target/css-gates`. Use `target/css-gates/imports` for an independent comparison with a preserved import baseline. The visual and Gallery scripts retain their usual result paths. Frame counts and case IDs supplement the original scripts' assertions. Diagnostics remain visible and do not serve as a visual score.

The independent `computed.py` fixture uses a direct external sheet. It checks the missing and cyclic custom-property warnings in check and emit, then compares exact dimensions, inherited color, font size and a valid fallback before activation, after activation and after reset. Invalid inline styles still fail compilation.

## Inputs and checks

The lockfile pins Pure.css 3.1.0, Pico 2.1.1, Bulma 1.0.4, Bootstrap 5.3.9, Tailwind CSS and its official CLI 4.3.5, and daisyUI 5.8.3. The original Tailwind build scans only App.rv. An independent official CLI build scans Responsive.rv for the breakpoint probes, with its SHA-256 pinned in visual.py. Keep its template tags unchanged. The runner verifies each SHA-256 from samples.json before copying the exact bytes to library.css. For an intentional upgrade review both the lockfile and hashes, then review the expected effects before accepting the new baseline.

- Cases 1–6 cover the main distributions. Cases 7–11 repeat the first five with uncompressed inputs. Each must pass check and emit and add a specific generated style absent with empty CSS.
- Cases 12–95 cover separate modules and variants. Six additional runs append the original audit's matching class to the existing div. These test import and compilation. A difference in generated output alone does not prove a particular property applied.
- A separate malformed sheet exercises recovery, warnings and preservation of a valid background after an unsupported override.
- See [warning categories and case counts](WARNINGS.md). The runner verifies CSS diagnostics and expands the parser totals. Reprocess an existing traced run with `python tools/css-compat/audit_warnings.py` from the repository root.
- The import runner starts one `check --emit-rust --batch --json` process. Each case receives a full check and desktop source generation. The [CLI protocol](../../docs/cli.md) sends a JSON check header and a length-delimited Rust body. Identical standalone sources can reference a verified earlier artifact from this run. The runner checks each SHA-256 and writes a separate `emit.out` for every case. Keep case directories distinct and unchanged until the run finishes.
- `check.out` retains the full check and `compile.log` retains the actual stderr trace. Each CSS warning must agree by file, byte offset, message and multiplicity. An incomplete frame, missing reference, input change, failed check, missing receipt or nonzero worker exit prevents publication of the import summary.
- For comparison, append `--single` to use one `check App.rv --emit-rust --json` process per case, or `--serial` for the original separate check and emit commands with matching `check.log` and `emit.log`. Use a fresh output directory for each run. Run `python tools/css-compat/test_imports.py target/debug/ruvue.exe` to compare the paths and exercise invalid input, corrupt frames and incomplete batches.
- Inspect results/summary.json and each case's check.out, emit.out and stderr logs. The CLI writes recovery warnings to stderr separately from check JSON. Counts include grouped parser warnings and deduplicated backend warnings. Do not interpret them as the number of unsupported declarations.

## Coverage and priorities

The original 4bf8c16 working tree failed check and emit on all eleven distributions. The first recovery pass passes 101 compilation cases and the following eleven style checks across the six libraries and their controls.

| Library | Added generated style |
| --- | --- |
| Pure | #0078e7 |
| Pico | Centered text |
| Bulma | Flex grow 1 |
| Bootstrap | #0d6efd |
| Tailwind | White text, #155dfc background, 16px horizontal and 8px vertical padding, 20px line height |
| daisyUI | Column flex direction, 40px size, #422ad5 base and #3b25c1 hover colors |

Direct style src files recover at selector branches, rules and declarations. Inline styles and nested imports retain strict diagnostics. Named layers inside qualified rules keep their cascade paths. Unsupported conditions are skipped as a unit. A skipped selector never becomes an unconditional match.

## Long-term targets

Priority sets the compatibility goal. Shared parser work can use smaller Pure and Bulma fixtures first. Keep all six libraries in every full run, preserve raw stylesheets, and do not transform template tags.

| Priority | Library | Acceptance focus |
| --- | --- | --- |
| P0 | Tailwind CSS | Official CLI output, utility layouts, spacing, typography, colors and responsive variants |
| P0 | daisyUI | Semantic components for AI-assisted development, themes, hover, focus and disabled states |
| P1 | Bulma | Pure CSS component layouts and modifiers |
| P1 | Bootstrap | Common web styles, forms, buttons, grids and theme variables |
| P2 | Pico CSS | Semantic element selectors and classless defaults |
| P2 | Pure.css | Basic resets, grid, menu and button regressions |

## P0 browser comparisons

After the six-library setup above, run the following from tools/css-compat in a virtual environment. Use a Ruvis checkout compatible with the CLI for native scenarios. If needed, set RUVIS_PATH to that checkout. Use the same CLI for both suites.

```sh
python -m pip install -r ../visual-requirements.txt
python -m playwright install chromium
python visual.py ../../target/debug/ruvue
```

Pass `--browser` with the path to an installed Chrome executable to skip the Chromium download. On Windows append .exe to the CLI path. The visual suite runs separately from Cargo tests because it needs the native host, a browser and fonts.

The browser reads the same unchanged template nodes as the native scenario. Only the document wrapper, zero body margin and block display for the window host are supplied by the browser harness. The CSS link points at the same hash-checked bytes as the style src. The small inline layout rules center the controls. The daisyUI button and badge fixtures fix widths for repeatability. The Tailwind fixture measures intrinsic width. The official Tailwind CLI scans the original App.rv, which includes all utilities used in Tailwind.rv.

The [69 visual cases](visual-cases.json) use scale 1. Each test captures native and browser frames from a shared event sequence. Inspect results/visual/comparison.png, summary.json, raw frames, native.json and native.log when a check fails.

| Fixture | Frames | Checks |
| --- | ---: | --- |
| Primitives | 3 | Flex and Grid shorthands, relative priorities, fixed units, static math and 2D transform order. Require exact full-frame RGB equality. |
| Canvas | 11 | Independent document boxes, margin collapse, borders, percentage sizes, background propagation and media widths. Require identical bounds and zero differing pixels. |
| Document | 11 | Conditions, compound selectors, live relations and cascade layers. Root and body source order, inherit, window override, initial, unset and inherited custom properties. Require exact box sizes, expected ink, glyph bounds and full-frame comparison. |
| Font | 4 | System UI at weights 400 and 600, explicit Arial before system-ui, and ui-sans-serif fallback. Check glyph bounds alongside whole-frame error. |
| Typography | 2 | Text border bounds, inherited spacing and glyph bounds. Arial does not establish variable-axis support. |
| Tailwind | 1 | Typography, padding and background |
| Responsive | 6 | 639/640, 767/768 and 1023/1024px. Each breakpoint changes the fill and adds 32px total horizontal padding. Each width launches a separate viewport. |
| Daisy | 16 | Light and dark default, Tab focus, click outside, hover, pointer down and release. Disabled controls retain their fill on pointer input. |
| Badge | 2 | Light and dark info badges |
| Keyboard | 3 | Initial state and two Tab presses. The ring must move to the second control and disappear from the first. |
| Boundary | 3 | One control, two consecutive Tab presses. Check focus entry and traversal out of the page separately from pointer blur. |
| Mix | 4 | Independent OKLab, linear sRGB, OKLCH hue wrap and nested two-stop interpolation probes. |
| Theme | 3 | One native Rust instance changes light to dark and back with two clicks. The browser mirrors the action with a dataset update. Both the parent background and inherited button color are sampled. |

Each frame compares the exact sampled fill and background. The solid-fill edges may differ by at most two pixels, with three levels of per-channel tolerance for locating the edges. Whole-frame mean absolute RGB error must stay at or below 1.5 on a 0–255 scale. Focus comparisons additionally sample the two-pixel ring and two-pixel gap outside the control. Report crops are for review only. The checks use the original full frames.

## Scope and next work

- Width queries accept inclusive min-width, max-width, width >= and width <= in px, rem or em if the threshold resolves to whole pixels. The initial font size is 16px. Escaped colons in static utility classes are distinct from pseudo-classes.
- Bound data attributes are projected into equality tests from the local stylesheet. The existing limit of eight local boolean conditions per node applies. The native Rust fixture uses a conditional string expression. This does not implement arbitrary DOM attribute mutation.
- Supported nested selectors include guarded active states, simple attribute exclusions and recoverable focus lists. Signed outline offsets use native geometry and clear on state changes.
- Ruvue selects exit at nonmodal Tab boundaries. The single-control blur probe clicks the stage. The two-control probe checks actual keyboard navigation. Animation timing, resizing a running window and arbitrary theme sets remain outside this gate.
- Logical spacing resolves after variable substitution using the computed direction. Nested width and reduced-motion queries preserve the position of each declaration run, including across repeated imports.
- CSS color interpolation supports two weighted stops in srgb, srgb-linear, oklab and oklch. Other interpolation methods remain unsupported. Conversion to the 8-bit target clips extended RGB channels.
- See [observed differences](DIFFERENCES.md). The visual command exits unsuccessfully on any mismatch, including known ones. Keep all six distributions in the regression run.

## Native interaction probe

Run `python tools/css-compat/interaction.py <path-to-ruvue>` from the repository root. The probe emits Interaction.rv and Elements.rv, appends Rust tests to both generated programs and runs Cargo against registry Ruvis 0.2.2 in the ignored results directory. It checks the scene cursor, programmatic selection of ordinary text, wheel chaining across two nested viewports, and progress paint before, during and after hover. The elements probe also checks native list, item, group and heading roles, initial focus, accessible description, hidden geometry, aria-hidden, inline run styles and type selectors. No external stylesheet or reference image is rewritten. The probe needs the desktop build dependencies but opens no window.

## Live CSS relations and typography

Run these checks from the repository root with the same CLI and renderer as the visual suite.

```sh
python tools/css-compat/relations.py target/debug/ruvue
python tools/css-compat/text_case.py target/debug/ruvue
python tools/motion/release.py target/debug/ruvue
```

The relation probe toggles a checkbox twice. It checks a non-adjacent control, sibling widths, ancestor and root tokens, and a narrow fractional media interval in both native hosts. The text probe compares rendered Unicode case transformations against literal text and verifies that each reference differs from the unchanged source. The release probe checks immediate and settled transform reset. The Chrome suite retains the original 64 frames and adds five document cases covering conditions, compound matching, live relations and cascade layers. The gallery retains its 12 immediate comparisons and adds six settled comparisons after 1,000 ms of virtual time.

## State and generated box regressions

Run from the repository root after installing the dependencies above. Use the same CLI for each command. On Windows add the executable suffix. The generated box check accepts the same optional `--browser` argument as the visual suite.

```sh
python tools/css-compat/states.py target/debug/ruvue
python tools/css-compat/generated.py target/debug/ruvue
```

The state probe compiles States.rv with the pinned official Tailwind CLI into an isolated directory, verifies the CSS digest and checks computed bounds in both hosts. The generated box probe compares exact red and blue fill masks with Chrome before, during and after keyboard focus. It separately checks element bounds and the presence of both generated text colors. It does not require identical glyph rasterization. The relations probe also exercises ordinal formulas, mixed checkboxes, focus invalidation and host color preference under a local author scheme. Pass `--browser <executable>` to relations.py to check the same filtered sibling fixture against Chrome. The browser and both hosts check twelve exact width and height pairs across initial, checked and restored states. The fixture includes overlapping filters, a nonmember, nested negation and following siblings.
Run `python states.py <cli> --browser <chrome>` to compare both pinned Tailwind CLI outputs with Chrome and both hosts. The second source pair (`variants.css`, `Variants.rv`) checks peer selection, keyboard focus visibility, group focus and rollback with exact button bounds. The original sample hashes are unchanged. The separate `relations.py` probe also checks mounted child positions and overlapping logical ancestor paths.

The generated box probe also compares a permanent green sibling decoration and a magenta focus decoration. Chrome must produce exactly 256 and 512 colored pixels respectively when present. Both hosts must match the spatial masks during focus and rollback. The relations probe checks six more exact bounds for horizontal logical sizes, physical properties in both declaration orders, conditional sizing and removing a maximum.

The logical child probe checks seven steps with Tab and Space. It verifies that the nested checkbox cannot satisfy a direct-child predicate, that :where() retains zero specificity, and that a checked sibling changes the filtered rank and restores it on release of the checked state.

Keep two separate run.py directories and use `python audit_warnings.py --compare BASELINE CURRENT` from this directory. The JSON separates added and removed events by case and byte offset before grouping identical diagnostic categories, stages and samples. Each location contains the case ID, CSS byte offset and occurrence count. The comparison checks recorded sheet digests, file names and actual template bytes. It does not compare screenshots or infer rendering quality.

Run `python tools/css-compat/placeholder.py <cli> --browser <chrome>` from the repository root with the visual test dependencies installed. The probe uses a hand-written cascade and a separate SHA-256 pinned Tailwind CLI build from Placeholder.rv and placeholder.css. It checks editor and placeholder colors in both hosts, then compares dominant glyph colors in Chrome and both hosts before focus, on focus, after typing, after clearing and after blur. Host text crops must be identical. Browser crop MAE and glyph bounds are reported separately. The original 101 import samples do not exercise these editor states.

Use `python tools/css-compat/audit_warnings.py --media target/css-gates/imports` to list complete media query preludes, including comma-separated alternatives, with case IDs, byte offsets, parser stages and the original first-branch labels. This view reads the original CSS at each offset after verifying its digest.

Run `python tools/css-compat/floating.py <cli> --browser <chrome>` to exercise the pinned daisyUI 5.8.3 components/label.css. The input retains a label, span and input in both renderers. Five frames check empty, focused, filled and blurred, cleared while focused, and empty after blur. Each frame checks the presence of title and placeholder ink separately. Native runs also assert the placeholder color and Chrome checks computed opacity. Frame MAE is reported without alignment or pixel correction. This probe complements the existing Gallery thresholds and the nine-step editor visibility test in relations.py.

### Drawer state and keyboard access

The state suite imports the original pinned daisyUI drawer.css and verifies its digest. Two inputs share one boolean model. The browser mirrors that binding through a change listener. Toggling the model sets and clears the root custom property through the zero-specificity nesting reference. The same inline width expression consumes the property in Chrome and both Rust paths. All three must produce 160, 120 and 160 CSS pixels.

Run `python tools/css-compat/states.py <cli> --browser <chrome> --drawer-focus` to additionally require direct Tab and Space access to the original zero-sized drawer toggle. This independent assertion fails on registry Ruvis 0.2.2. The model test does not establish keyboard access, drawer layout or scroll locking.

The browser-backed state suite also runs `filter.py <cli> --browser <chrome> --drawer` with [DrawerSide.rv](DrawerSide.rv). This checks the full 96 × 64 marker and both hidden frames, requires identical native renders and reports absolute bounds and RGB differences against Chrome in target/css-drawer/comparison.json. The marker has a 22 px vertical offset on registry 0.2.2. No alignment is applied before comparison.

### Shadow color and reset

[shadows.py](shadows.py) checks inherited color, a later local color override, omitted color, explicit currentColor and clearing the inset on a checked-state change. The 104 × 56 region includes the full panel and its shadow, separated from the checkbox focus ring. Every RGB pixel must match Chrome on both native execution paths across all three frames. Add `--spread` to compare a square box with 4 px outer spread instead of horizontal offset. This separate strict probe fails on registry Ruvis 0.2.2 with 32 different pixels per frame.

### Sibling state lists and Swap

[siblings.py](siblings.py) verifies the digest of daisyUI 5.8.3 swap.css and loads it unchanged. The four frames exercise initial state, an unrelated checked input, the actual source and reset. Both native executions must match each other exactly. Chrome and native renders must each contain the expected areas of both swap markers, the generated decoration and the following sibling. The browser mirrors the two inputs sharing a Rust model field.

Run `python tools/css-compat/siblings.py <cli> --browser <chrome> --strict` for the full RGB comparison with the original parent. Registry Ruvis 0.2.2 retains a layout difference because inline-grid in normal flow is unsupported. The separate `--flex --strict` control changes only the parent formatting context and requires exact full-frame parity. Its successful blockification does not establish normal inline layout support.

### Registered values, scopes, controls and software layers

The standard verify.py gate also runs these fixtures. Use the same CLI for all tests.

- computed.py checks registration defaults, inheritance, invalid typed values, scope proximity, exclusion and dynamic roots against browser geometry.
- open_state.py checks select activation, Escape and option selection. A button with aria-expanded alone must not match :open.
- disclosure.py checks two independent disclosures against Chrome using both Rust and script hosts, including keyboard traversal, collapse focus and malformed markup.
- constraints.py checks single email syntax, required checkboxes, independent ARIA values, readonly and disabled fields and :has() rollback.
- layers.py checks the conic field, ellipse, subtree mask and removal. Its additional --strict option reports non-identical RGB regions even for one-level quantization differences.

## Property and software paint probes

Run `python tools/css-compat/properties.py target/debug/ruvue target/properties.csv --check`
to compare 496 sampled declarations with [properties.csv](properties.csv). Each row
names one tag, one value and the expected CLI context status and diagnostic codes.
An accepted sample proves only the absence of a diagnostic in that fixture.
The reset-only probes use CSS-wide keywords. Flex direction, wrapping, flow and
line count use a flex container. Each tag has a separate empty control.

The default driver uses one `context --batch --json` process and recompiles each
fixture after rewriting its entry. Pass `--wide` to test the five CSS-wide values
on each accepted declaration. Use `--serial` to compare with fresh CLI processes.
After a contract change, review the implementation and negative controls before
editing `apps/cli/src/css_contract.rs`. Regenerate the probe table with
`tools/docs.py`. For example, support for `background-repeat: no-repeat` does not
imply support for tiling or for every global keyword.

### Optional Stylo preflight

Build the [separate executable](../css-reference/README.md) and run the following
from the repository root in PowerShell.

```powershell
$tool = (Resolve-Path tools/css-reference/target/release/css-reference.exe).Path
python tools/css-compat/properties.py target/debug/ruvue.exe target/properties.csv --wide --check --stylo $tool
python tools/css-compat/test_diagnostics.py --cli target/debug/ruvue.exe --stylo $tool --compare-properties
```

Supply `--stylo EXE` to `properties.py`, `run.py` or `verify.py`. For a parent
verification driver, set `RUVUE_CSS_PREFLIGHT` to the absolute executable path
for `verify.py`. Only the property and import gates receive the option. View
`*.stylo.json` beside the output CSV and `stylo.json` in each import directory.
Findings are advisory. A tool failure, incomplete output or an invalid reply
fails the opted-in step. Browser references, rendering, warnings, check/emit
comparisons and Ruvue outcomes still run independently.

Only syntax results are cached under `target/css-stylo` or `--stylo-cache DIR`.
The key includes the protocol version, executable digest and exact UTF-8 CSS.
Each record has an integrity checksum. Missing and corrupt entries are recomputed,
and a new tool invalidates old entries. Each group retains only the current
corpus. The tool does not fetch imports. No DOM, computed values, compilation
verdicts, Chrome captures or renderer results are reused by this cache.

[Edges](edges.py), [compositing](composite.py) and [blur](blur.py) compare both
Rust hosts with Chrome. The first two require exact RGB for all three regions
at rest, after switching and on rollback. The blur probe checks for a softened
edge, prints every region's mismatch and requires exact removal, an unchanged
control and equality between hosts. [Wrapping](wrapping.py) checks the line box and both overflow axes. See the [scope and limitations](../../docs/css-properties.zh-CN.md).
