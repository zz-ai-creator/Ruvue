# CSS Gallery · 六库样式展示

每个文件都是可单独启动的原生示例。用 Tab 观察键盘焦点，用鼠标查看按钮悬停和按下状态。按钮不执行业务操作。展示区和标题共用 exhibit.css，组件使用原库样式。每个页面只导入一个库。

| 页面 | 默认帧 MAE | 首次 Tab MAE | 对照内容 |
| --- | ---: | ---: | --- |
| [Tailwind CSS](Tailwind.rv) | 0.150 | 0.394 | 工具类、圆角、禁用透明度、状态标签 |
| [daisyUI](Daisy.rv) | 0.307 | 0.299 | 浅色主题按钮、语义变体和徽章 |
| [Bulma](Bulma.rv) | 0.149 | 0.150 | 按钮、状态色和标签 |
| [Bootstrap](Bootstrap.rv) | 0.162 | 0.240 | 按钮和徽章 |
| [Pico CSS](Pico.rv) | 0.620 | 0.879 | 原生按钮、轮廓和对比色 |
| [Pure.css](Pure.rv) | 1.281 | 1.434 | 按钮、禁用和按钮组 |

## 准备并运行

从仓库根目录执行。使用与当前 Ruvue 匹配的 Ruvis 工作树。Windows 可给可执行文件追加 .exe。

```sh
cargo build --locked -p ruvue-cli
cd tools/css-compat
npm ci
npx --no-install @tailwindcss/cli -i gallery.css -o output-gallery.css --minify
cd ../..
python examples/css-gallery/gallery.py
target/debug/ruvue run examples/css-gallery/Daisy.rv
```

gallery.py 在复制前检查 SHA-256。Tailwind 使用官方 CLI 单独扫描 Tailwind.rv，修改工具类后需重新构建并核对哈希。其他五库直接使用[兼容测试集](../../tools/css-compat/README.md)锁定的发布文件。vendor 和 results 为本地生成目录。

## Chrome 对照

```sh
python -m pip install -r tools/visual-requirements.txt
python -m playwright install chromium
python examples/css-gallery/gallery.py --cli target/debug/ruvue
```

可用 `--browser` 指定已安装的 Chrome 可执行文件。浏览器保留模板标签、类名和样式顺序，只提供文档外壳、body 零边距和 window 块级容器。smoke.json 录制初始状态和首次 Tab。results/comparison.png 从左到右为浏览器、Ruvue、绝对差异。每个子目录保留完整截图和 native.log。

上表为 Windows、Chrome、原生 Ruvis 在 840×480、缩放 1 下的一次记录。全帧 RGB 平均绝对误差使用 0–255 量程，任一帧超过 1.5 时命令写完报告后返回非零。首次记录有 8 帧超限，当前 12 帧均达到全帧门槛。该指标含公共展示区，无法证明每个控件都正确，也不代表整库还原率。另有 50 帧交互、字体和像素探针由独立回归套件执行。

## 首次超限的 8 帧

默认帧和首次 Tab 帧共用组件布局。对照用同一套 CSS 和标签，未针对颜色、边距或字宽做截图补偿。

| 库 | 初始默认 / 焦点 | 主要原因与验证 |
| --- | --- | --- |
| Tailwind | 2.434 / 2.673 | html 根字体栈没有传入控件。首个按钮曾约 123px 宽，Chrome 为 115px。文档根样式参与继承后，按钮宽度和后续排列接近参考。 |
| Bulma | 8.546 / 8.570 | em、变量和 calc 影响内边距，box-sizing 继承影响行高。按钮显式继承的 body 字体栈此前为空，补齐后默认误差由中间值 1.767 降到 0.149。 |
| Pico | 13.525 / 13.762 | :where(:root) 的百分比字号、:is() 变体、disabled 属性和字体回退共同影响外观。当前只覆盖按钮，旧环境中 strong 另有 RV9001 诊断。 |
| Pure | 3.819 / 3.898 | 百分比字号、em 内边距、无边框重置和禁用状态改善了前两行，按钮组仍有行内布局差异。 |

daisyUI 在文档字体栈生效后曾短暂退回 2.158 / 2.171。使用独立缓存重建 Ruvis 并核对平台通用字体、显式字体优先和 600 字重后，恢复到门槛以内。分离 html、body、window 的样式计算后，默认和焦点帧误差从 0.631 / 0.623 降至 0.307 / 0.299。html 和 body 仍无独立布局盒。

## 保留的局部差异

summary.json 的 row_mae 和对照图注明每一行在浏览器原坐标上的误差，不重新对齐。Pure 的 Button group 局部 MAE 为 5.380，浏览器横排，原生纵排并溢出，仍缺 inline-block 行内格式化、部分边框和词间距支持。Pico 首次 Tab 的 Actions 行 MAE 为 2.123。行指标用于定位，原全帧门槛保持不变。
