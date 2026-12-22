# 原生界面中的 CSS 库

[English](libraries.md) · [CSS](../reference/css.zh-CN.md) · [JSON](../media/css-gallery.json)

六个示例都用原生引擎运行。Chrome 和 Ruvue 读取相同的模板标签、类名和样式表。Tailwind CSS 由官方 CLI 扫描模板生成，其余五库使用锁定版本的发布文件。点击库名可查看对应模板。

## 如何读这张表

数据来自 [GitHub Actions 的 Windows 桌面验收](https://github.com/zz-ai-creator/Ruvue/actions/runs/51020960876)（报告提交 `3727a29`）。每页以 840 × 480、1 倍缩放对照。Chrome 截图时会直接完成有限过渡，因此原生端保留首次 Tab 的即时帧，再推进 1 秒，用同一张 Chrome 焦点图比较稳定帧。

表中数值是 RGB 通道平均绝对误差（MAE，0–255），越低越接近，0 表示逐像素一致。本轮 18 次全帧对照均满足 MAE ≤ 1.5。结果只覆盖表中示例，不能推算整库兼容率。

| 示例与版本 | 默认 | 首次 Tab | Tab 后 1 秒 |
|---|---:|---:|---:|
| [Tailwind CSS 4.3.5](../../examples/css-gallery/Tailwind.rv) | 0.151 | 0.394 | 0.394 |
| [daisyUI 5.8.3](../../examples/css-gallery/Daisy.rv) | 0.298 | 0.291 | 0.291 |
| [Bulma 1.0.4](../../examples/css-gallery/Bulma.rv) | 0.150 | 0.296 | 0.151 |
| [Bootstrap 5.3.9](../../examples/css-gallery/Bootstrap.rv) | 0.159 | 0.515 | 0.160 |
| [Pico CSS 2.1.1](../../examples/css-gallery/Pico.rv) | 0.677 | 1.027 | 0.679 |
| [Pure.css 3.1.0](../../examples/css-gallery/Pure.rv) | 0.818 | 0.834 | 0.834 |

## 局部差异

Pure.css 的 Day、Week、Month 已在同一行，按钮组两帧的局部 MAE 均为 0.900。Pico CSS 首次 Tab 时，Actions 行的局部 MAE 为 2.305。整帧误差从 1.027 降到稳定后的 0.679。局部误差按 Chrome 原坐标计算，用于定位差异。

下图从左到右为 Chrome、原生渲染和绝对差值。每个示例展示默认与首次 Tab 两帧。稳定帧数据见 [JSON](../media/css-gallery.json)。[复现步骤](../../examples/css-gallery/README.md) · [历史问题与复现条件](../css-compat-issues.zh-CN.md)

[![Chrome · Ruvue / Ruvis · RGB](../media/css-gallery.png)](../media/css-gallery.png)
