# CSS libraries in native views

[简体中文](libraries.zh-CN.md) · [CSS](../reference/css.md) · [JSON](../media/css-gallery.json)

All six examples run with the native engine. Chrome and Ruvue use the same template elements, classes and stylesheets. The official Tailwind CLI scans the template to generate CSS. The other five examples use pinned release files. Select a library to inspect its template.

## Reading the results

These measurements come from a [Windows desktop run on GitHub Actions](https://github.com/zz-ai-creator/Ruvue/actions/runs/51020960876) (reported revision `3727a29`). Each page uses an 840 × 480 viewport at 1×. Chrome completes finite transitions when capturing the reference. The runner compares that focus image with the native frame immediately after Tab and again after advancing the native clock by one second.

The table shows mean absolute error (MAE) across RGB channels on a 0–255 scale. Lower values are closer and zero means every pixel matches. All 18 full-frame comparisons met the MAE ≤ 1.5 threshold. These results cover only the linked examples.

| Example and version | Default | First Tab | 1 s after Tab |
|---|---:|---:|---:|
| [Tailwind CSS 4.3.5](../../examples/css-gallery/Tailwind.rv) | 0.151 | 0.394 | 0.394 |
| [daisyUI 5.8.3](../../examples/css-gallery/Daisy.rv) | 0.298 | 0.291 | 0.291 |
| [Bulma 1.0.4](../../examples/css-gallery/Bulma.rv) | 0.150 | 0.296 | 0.151 |
| [Bootstrap 5.3.9](../../examples/css-gallery/Bootstrap.rv) | 0.159 | 0.515 | 0.160 |
| [Pico CSS 2.1.1](../../examples/css-gallery/Pico.rv) | 0.677 | 1.027 | 0.679 |
| [Pure.css 3.1.0](../../examples/css-gallery/Pure.rv) | 0.818 | 0.834 | 0.834 |

## Local differences

Pure.css now places Day, Week and Month on one row. The button group has a local MAE of 0.900 in both captures. The Pico CSS Actions row measures 2.305 immediately after Tab. Its full-frame error drops from 1.027 to 0.679 after settling. Row measurements use the original Chrome coordinates to locate differences.

The columns show Chrome, native rendering and absolute differences. Each example has a default and an immediate focus capture. See the [JSON](../media/css-gallery.json) for settled values, the [reproduction steps](../../examples/css-gallery/README.md) and the [historical issue log](../css-compat-issues.zh-CN.md).

[![Chrome · Ruvue / Ruvis · RGB](../media/css-gallery.png)](../media/css-gallery.png)
