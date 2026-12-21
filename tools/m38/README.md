# Fixed-height component rows

Opt in with `<div windowing="fixed" class="viewport">`. Omit the attribute or use `none` to mount all rows. [Editors.rv](Editors.rv) uses a keyed Rust component with its own editable state. Component instances survive scrolling. Only visible rows have native scene nodes.

Use one vertical, non-wrapping flex scroll container per view and one direct keyed repeat. Set positive fixed CSS heights on both container and row. Use non-growing, non-shrinking rows in normal flow. Keep vertical padding, borders, gaps and row margins out of the interval geometry. Put decoration inside the row. Dynamic heights, nested repeats and conditional filtering are outside this contract. Older hosts must be rebuilt to read the new binding flag.

Run `python tools/m38/fixed.py <cli>` from the repository root. It checks the row count with both configurations on one binary, as well as invalid values and unsupported geometry. On Windows, `python tools/m38/watch.py <cli>` uses a temporary copy to switch the interval on and off and checks the host process, binary timestamp and mounted nodes. Run `python tools/m38/window.py <cli> --memory` for the software RGB and memory comparison. The internal environment switch used by the comparison is unnecessary for applications.

On Windows at 125% DPI, run `python tools/m38/access.py software.json` with the software build report for Window.rv. The probe only reads buttons owned by the launched process. Two six-notch wheel messages and their reversals produce first indices 0, 9, 18, 9 and 0, with exactly ten distinct named buttons in order. This checks UI Automation exposure, not spoken output or offscreen virtual item navigation.

## P10 projection check

Run `python tools/m38/window.py target/debug/ruvue.exe --memory` with the selected Ruvis checkout in `RUVIS_PATH`. The original full/interval comparison remains intact. The additional public fixed-window run clears the experimental switch, uses a 100,000-item Rust list and verifies twelve consecutive updates including a round trip off screen. Inspect `target/m38-window/public-fixed.json` for the native worker's projection time in nanoseconds. These timings exclude presentation. Use separate optimized builds for performance comparisons.

A stable leaf update retains the committed active set. The worker keeps the dirty row until publication so intermediate events cannot overwrite its delta. A new dependency, structural change, speculative revision or component reference can require the full projection path. The initial Rust model and component lifetimes are still proportional to the item count. For packed snapshots the host validates every row but builds its binding map on first access. A structural patch materializes the table. Accessed maps remain cached for the lifetime of that snapshot.

### Local Windows comparison

Both builds used Ruvis `70ec16e`. The baseline was Ruvue `5e9dc86`, the candidate `e16fc63`. The M38 Window fixture used the public fixed flag and a 240 px viewport. Each size and build ran in ten fresh Release software processes at scale 1, five pairs per launch order. Each process checked 36 steps, including twelve six-row scrolls each way and updates at both ends. All 720 paired frame hashes matched. Each sample contained ten visible row labels and ten mounted scene row roots.

| Rows | Build | Ready ms | Private MiB at ready | Working set MiB at ready | Last click ms | Projection ms | Forward / reverse ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 10,000 | baseline | 100.78 | 47.15 | 55.43 | 45.09 | 44.37 | 0.663 / 0.550 |
| 10,000 | candidate | 88.84 | 38.19 | 46.63 | 0.704 | 0.033 | 0.607 / 0.542 |
| 100,000 | baseline | 971.59 | 415.45 | 411.08 | 540.49 | 539.68 | 0.620 / 0.521 |
| 100,000 | candidate | 865.16 | 298.96 | 296.70 | 0.582 | 0.031 | 0.635 / 0.543 |

Values are medians, with per-process medians for scrolling. Ready measures the offline host's initialization. At 100,000 items its maximum rose from 1451 to 1675 ms. A concurrent debug build also caused a 5 s settlement timeout. The isolated rerun passed with the same timeout. These results do not establish faster scrolling or bounded memory. This path uses Ruvue scene intervals and does not exercise Ruvis keyed patches. RV-Explorer's manual pool and desktop presentation require separate measurements.
