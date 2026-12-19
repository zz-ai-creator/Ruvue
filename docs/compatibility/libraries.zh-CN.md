# 原生界面中的 CSS 库

[English](libraries.md) · [CSS](../reference/css.zh-CN.md) · [JSON](../media/css-gallery.json)

本页引用 CSS UI 并行工作树同一轮留存结果，仅代表这些用例。当前分支尚未合并该工作树，不能据此推断全库兼容。CSS 集成示例允许使用 TypeScript，保留原库 CSS 和模板标签。

分别看三类结果。CSS UI 报告 101 个检查与生成用例、11 个样式断言通过。视觉对照计算 Chrome 与原生截图的 RGB 通道平均绝对误差（MAE）。12 个全帧均达到原有 1.5 阈值，只有 0 才表示完全一致。

| 库 | 默认帧 | 首次 Tab |
|---|---:|---:|
| Tailwind CSS 4.3.5 | 0.150 | 0.394 |
| daisyUI 5.8.3 | 0.307 | 0.299 |
| Bulma 1.0.4 | 0.149 | 0.150 |
| Bootstrap 5.3.9 | 0.162 | 0.240 |
| Pico CSS 2.1.1 | 0.620 | 0.879 |
| Pure.css 3.1.0 | 1.281 | 1.434 |

请放大观察 Pure 的 Button group。该组应横排，实际纵排溢出，两帧的局部 MAE 都为 5.380。Pico 首次 Tab 后 Actions 区域为 2.123。[问题台账](../css-compat-issues.zh-CN.md)保留了其他批次的数据，包括 Daisy 另一轮测量值。请按批次比较。

[![Chrome · Ruvue / Ruvis · 绝对差值](../media/css-gallery.png)](../media/css-gallery.png)

快照来自 CSS UI 工作树的 `examples/css-gallery/results`。复现时在该工作树的 `tools/css-compat` 安装锁定依赖，按其 README 生成 Tailwind 展示文件，再执行 `python examples/css-gallery/gallery.py`。合并后重新记录库版本、渲染器版本和局部误差。
