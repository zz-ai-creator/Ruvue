# CSS Lite 盒模型对照

[English](css-parity.md) · 简体中文 · [M10](m10.zh-CN.md)

在仓库根目录运行，使用 Python 3.12、已安装的 Chrome、Ruvis 开发版源码及当前版本的 CLI。建议在虚拟环境中安装 Python 依赖。Ruvis 不在相邻目录时设置 `RUVIS_PATH`。必要时将 `ruvue` 换为 CLI 可执行文件路径。

```sh
python -m pip install playwright==1.66.0 Pillow==12.2.0
python tools/css-parity.py --cli ruvue --channel chrome
```

Microsoft Edge 使用 `--channel msedge`。Playwright Chromium 需先运行 `python -m playwright install chromium`，再使用 `--channel chromium`。浏览器仅载入内联测试内容。[测试脚本](../tools/css-parity.py) 在两端渲染同一份 [Boxes.ruvue](../crates/ruvue-backend-ruvis/tests/fixtures/parity/Boxes.ruvue)。浏览器使用相同的元素树和局部样式，将 `window` 映射为占满视口的 main，清除 body 外边距并启用 border-box。两端使用相同方向、主题和视口。覆盖显式 Flex 和 Grid 布局、内边距、边框、rem、calc、样式变量、媒体查询和纯色。下方另列控件和文字对照。

通过 PowerShell 7 运行 `pwsh -File tools/verify.ps1 -WebParity` 可一并运行工作区检查、原生 CLI 集成测试和 Web 对照。测试需要 QuickJS、V8 和可用的桌面环境。

## 验收

- 宽 320 和 640 逻辑像素，高 280，缩放 1× 和 2×，浅深主题，LTR 和 RTL。每组比较 11 个标签。
- 位置和尺寸允许 1 逻辑像素误差。9px 间隙的实际绘制边缘及宽度必须完全一致。计算背景色、叶节点中央纯色和上边框中点颜色须精确一致。失败返回非零退出码。
- 查看 `target/css-parity/report.json`、同目录的成对 PNG 和 RGB 绝对差异图。间隙边缘使用左闭右开的物理像素区间。原始差异像素数包含圆角抗锯齿及边缘取整差异，单独列出。仓库不保存基准图。

## 测量结果

Chrome 159.0.8154.59 对照的 16 组共 176 个盒子通过。1× 和 2× 的几何最大误差均为 0.5 逻辑像素，纯色采样全部相同。原先向外取整使 1× 下 9px 间隙缩到 8px。Ruvis 调整了普通布局框的共享边缘取整，未修改组件间距。宽度 320 时两端间隙均为 [156, 165) 和 [312, 330)，宽度 640 时为 [316, 325) 和 [632, 650)。每图仍有 16 至 48 个像素不同，需区分圆角抗锯齿和布局误差。

## 控件与编辑器

[Editor.ruvue](../crates/ruvue-backend-ruvis/tests/fixtures/parity/Editor.ruvue) 的同一份 CSS 用于 Chrome 和原生控件。测试固定 240 × 120，使用 Segoe UI 14px/20px、字重 600、8px 水平内边距。通过键盘聚焦、按下已聚焦目标、从另一目标直接按下，分别核对焦点与按压样式。测试使用显式自定义焦点边框，浏览器和原生默认轮廓另行处理。

- 1×、2× 的 8 组静止和交互状态均通过。输入框和按钮的填充、边框采样要求精确一致。另测切换颜色后可撤销输入。
- 使用 HHHH 检查 1×、2× 的左右起始对齐。亮度阈值 128，每条墨迹边缘允许 1 逻辑像素误差。4 组均通过。Chrome 与原生输入框的纵向范围均为 [28, 38)。RTL 横向范围在两种缩放下均为 [179, 218)。该项测的是编辑器内的字形覆盖范围，不能替代文本基线测量。

脚本同时产出 controls 和 editors 记录。测试仅覆盖明确指定的 CSS 子集，浏览器系统控件、原生菜单和真实输入法候选窗口需要独立验证。

## 祖先交互与透明度

[Within.ruvue](../crates/ruvue-backend-ruvis/tests/fixtures/parity/Within.ruvue) 在 1× 和 2× 检查静止、悬停、按下、聚焦并悬停、仅聚焦和失焦。输入框嵌套在组内两层。组内交互时，组外同类名的底线颜色必须保持不变。另对这个无点击事件的普通元素直接悬停、按下和释放，验证 CSS 命中。所有采样颜色均须与 Chromium 精确一致。

同一用例检查浅色、深色与高对比度背景下的 0.7 透明度。第一列仅绘制填充，第二列同时绘制填充和边框。Chrome 前两种背景的两列结果均分别为 #e9e9e9 和 #3a3a3a。黑底上的 #3ff23f 单独绘制为 #2ca92c，组合绘制为 #2caa2c。相差一级也判定为失败。

## 参考图稳定性

等待字体载入、动画结束，确认布局跨连续动画帧稳定。每个状态隐藏闪烁光标，连续采集 5 张完整图像。先比较相邻帧的 RGB 像素，任何像素变化都中止验收。禁止依据原生图像挑选参考帧。

每次运行在 `target/css-parity/references/` 保留各帧哈希、图像、变化范围与差异图。顶层报告初始状态为未完成，仅当全部比较结束后才允许标记通过。[负例](../tools/test_css_parity.py) 持续改变背景，要求工具拒绝该参考图。

矩阵包含 60 组参考图、300 次采集，覆盖 16 组布局、8 组控件状态、4 组编辑器字形、18 组祖先与普通元素交互、4 组[矢量图](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Vector.ruvue)。矢量图检查墨迹范围及继承色和悬停色。

控件用例在 1×、2× 分别检查四边的 2px 内描边和相邻填充。可见的自定义描边替代系统焦点环，标签仍在原有盒子内居中。

另有 8 组 [Edges](../crates/ruvue-backend-ruvis/tests/fixtures/parity/Edges.ruvue) 检查四边颜色、独立轴溢出和指针命中，2 组 [Baseline](../crates/ruvue-backend-ruvis/tests/fixtures/parity/Baseline.ruvue) 精确比较 14px、32px 混排 H 的墨迹下边界。

Edges 还对整张 RGB 图做零容差检查并保留差异图。当前 1× 每帧有 1 个像素、2× 每帧有 2 个像素在双色交界处蓝通道相差 1 级。即使采样点全部一致，该项仍失败。

## 独立整图回归

运行以下命令。每个用例保存 5 张稳定浏览器原图、原生图、逐帧绝对差异图和 raster.json。任意通道、任意一帧出现差异均失败。第二条命令单独用于诊断，不能替换默认参考图。

```sh
python tools/raster-parity.py --cli "$RUVUE"
python tools/raster-parity.py --cli "$RUVUE" --software-diagnostic
```

Chrome 159 默认使用 GaneshGL 和 ANGLE D3D11。下表为 1× / 2× 每帧不同的像素数量。两种路径的 14 个状态各自连续 5 帧稳定。

| Fixture | Chrome GPU | Chrome software |
| --- | --- | --- |
| Edges | 1 / 2 | 0 / 0 |
| Rounded | 0 / 8 | 79 / 182 |
| Baseline | 203 / 399 | 203 / 399 |
| FloatText | 4600 / 14170 | 4600 / 14170 |

CDP 与原生字形记录均指向 SegoeUI，字重 400。Baseline 的墨迹底边相同，覆盖率仍不同。FloatText 中左浮动框为 60×40，容器宽 200，行高 20。浏览器五行的起点为 60、60、0、0、0。当前原生文本测量只接收矩形。

### DirectWrite 与预乘覆盖复测

Chrome 159 默认 GaneshGL 路径的 14 组参考各有 5 帧稳定图像。启用 DirectWrite 和预乘覆盖后，Baseline 和 Rounded 的 1×、2× 整图 RGB 差异均降至 0。Edges 仍为 1 / 2 个像素，FloatText 降至 3451 / 11684 个像素，首个差异出现在物理行 45 / 89。整图验收仍未通过。此前软件诊断数据仅适用于当时的原生版本。

行段接入后，[FloatText](../crates/ruvue-backend-ruvis/tests/fixtures/parity/FloatText.ruvue) 的文字盒为 200×100，起点为 (0, 0)。1× 和 2× 各 5 帧均与 Chrome 整图一致，Rounded 与 Baseline 也保持零差异。Edges 的四种状态仍各有 1 / 2 个像素不同。
