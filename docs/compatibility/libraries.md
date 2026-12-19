# CSS libraries in native views

[简体中文](libraries.zh-CN.md) · [CSS](../reference/css.md) · [JSON](../media/css-gallery.json)

Snapshot from the parallel CSS UI worktree. These are measurements from one saved gallery run, not a certification of this branch or every component. CSS integration fixtures may use TypeScript. Keep original library CSS and template tags intact.

Separate the three checks. The CSS UI team reported 101 check/emit cases and 11 style assertions passing. The gallery measures the mean absolute RGB channel difference (MAE) between Chrome and native frames. All 12 full frames met the existing 1.5 threshold. A zero would indicate an exact match.

| Library | Default | First Tab |
|---|---:|---:|
| Tailwind CSS 4.3.5 | 0.150 | 0.394 |
| daisyUI 5.8.3 | 0.307 | 0.299 |
| Bulma 1.0.4 | 0.149 | 0.150 |
| Bootstrap 5.3.9 | 0.162 | 0.240 |
| Pico CSS 2.1.1 | 0.620 | 0.879 |
| Pure.css 3.1.0 | 1.281 | 1.434 |

Inspect Pure’s Button group. It overflows vertically instead of flowing horizontally, with local MAE 5.380 in both states. Pico’s Actions region after Tab measures 2.123. The [issue log](../css-compat-issues.zh-CN.md) retains other runs, including a different Daisy measurement. Do not mix runs.

[![Chrome · Ruvue / Ruvis · absolute difference](../media/css-gallery.png)](../media/css-gallery.png)

Source snapshot from `examples/css-gallery/results` on the CSS UI worktree. To reproduce there, install the locked packages in `tools/css-compat`, generate the Tailwind gallery file per that worktree’s README and run `python examples/css-gallery/gallery.py`. Record library versions, renderer revision and local errors again before reporting results on another branch.
