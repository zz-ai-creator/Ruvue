# Pulse Dashboard

[App.rv](App.rv) is a Rust music analytics dashboard. It uses two fixed weeks of fictional listening data. No network service, Node.js runtime or JavaScript engine is needed to run it.

From the repository root, with the built CLI on PATH, run

```sh
ruvue run examples/dashboard/App.rv --watch
ruvue test examples/dashboard/App.rv --scenario examples/dashboard/test.json
ruvue test examples/dashboard/App.rv --scenario examples/dashboard/showcase.json
```

Choose **Previous week** to recalculate the totals, sparklines, bars and device shares. Each week starts on its busiest day. Click a weekday below a bar to inspect the exact numbers. Switching themes keeps the selected week and day.

- Each sparkline uses its own seven-day minimum and maximum. Use it to compare the shape of a trend within a metric.
- The daily bars share a fixed 0–10,000 scale across both weeks. Rust supplies their heights and CSS handles column widths.
- The donut uses three weekly shares. Rust draws the arcs and sparklines with `CanvasSource`. The legend and daily readout expose the numbers as text.

## Layout checks

Run `python examples/dashboard/check.py target/debug/ruvue` (append `.exe` on Windows). Add `--capture` to regenerate all four README images. The check starts the same component at seven viewport sizes by changing only the initial window dimensions in temporary copies. It checks card positions and button colors on both sides of the breakpoints.

| Width | Metric cards | Charts |
|---|---|---|
| Above 960 px | Row | Side by side |
| 641–960 px | Row | Stacked, legend beside the donut |
| Up to 640 px | Column | Stacked, legend under the donut |

## CSS provenance

The [daisyui](daisyui/) directory contains the unchanged `theme/light.css`, `theme/dark.css`, `components/button.css` and `components/badge.css` from [daisyUI 5.8.3](https://www.npmjs.com/package/daisyui/v/5.8.3), plus the [MIT license](daisyui/LICENSE). The package version is pinned in the [CSS test lockfile](../../tools/css-compat/package-lock.json).

The Rust boolean `dark` binds to `data-theme`. The dashboard uses the theme's surface and text tokens, `btn`, `btn-outline`, `btn-primary` and `badge-success`. The CLI reports unsupported declarations, including noise textures, some shadows and `fit-content`. These warnings remain visible. The native screenshots document this example's rendering.
