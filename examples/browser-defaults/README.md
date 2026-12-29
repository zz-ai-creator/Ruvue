# Chrome 默认样式对照

在 VS Code 中打开 App.rv 或 Css.rv，使用 Ruvue 0.3.3 的侧边预览。App.rv 中的 ref 只供原生运行时初始化表单。插件不执行组件代码。

- App.rv 覆盖封版清单中 27 个标签里的 25 个。当前 CLI 元素清单另与能力参考逐项核对。28 个区域覆盖默认控件、变体、盒模型和溢出。window 对应固定尺寸的 main，text 对应 span，switch 只对照静态文字，option 和 br 等按所属控件比较。
- Dialog.rv 单独测试打开及关闭。surface 使用 ../bitmap/App.rv 的原生帧。二者均不计入像素一致率。
- Css.rv 组合使用 105 种属性和一个自定义变量。覆盖声明不代表穷举属性值、优先级、组合、动画过程或交互状态。transition 和 animation 仅检查静态状态。
- Chrome 参考页只为画布和样例容器设置基本几何约束。插件列使用 Chrome 加载插件输出的 HTML，图片由同一个本地测试资源提供。真实 Webview 列由 VS Code 开发宿主打开相同文件并调用 ruvue.openPreview，包含主题注入。

## 固定环境视觉回归

在简体中文 Windows 上使用 PowerShell 7、Python 3.12、Node.js 和 Rust。默认使用锁定的 Ruvis 0.2.6 注册表包。RUVIS_PATH 可指向同版本源码。首次检出后在 Ruvue 根目录运行以下命令。

    npm ci --prefix editors/vscode
    pwsh -NoProfile -File tools/visual-regression.ps1

后续只需第二条命令。脚本在 target/visual-env 安装锁定的 Python 依赖，执行检查器单元测试，运行插件测试，重新打包插件，构建 CLI 并运行 56 个基础区域及 39 个扩展检查点。可用 tools/verify.ps1 -Visual 联合运行 Core 和这组检查。自动化环境应检查进程退出码，任何环境错误、构建失败或回归都会返回非零值。

- 真实预览需要 VS Code 1.151.0（Chromium 150.0.7871.250）。默认读取当前用户安装目录，可用 RUVUE_CODE_EXE 指定对应的 Code.exe。脚本启动一次性用户目录和独立扩展目录，使用 Default Dark Modern、zh-CN、1×，等待字体和图片就绪，连续两帧截图及布局一致后截取 1040 × 1072 的画布。无需修改日常编辑器配置。
- Webview 逐项检查布局框、字号、行高、差异像素、RGB 总误差与最大通道误差。已知例外为 notes 的缩放手柄（20 像素）。每页样例外单独限制为 1072 个像素，对应当前画布最左列。每个目录的 webview.png 保留原始画布。--check 直接调用时须先运行 npm --prefix editors/vscode run build。
- visual-lock.json 固定 Chrome 159.0.8154.59。首次运行从 Program Files 下的 Google/Chrome/Application 复制 chrome.exe 和对应版本目录至 target/visual-chrome。也可将 RUVUE_CHROME_DIR 指向含有相同二进制文件的 Application 目录。升级系统浏览器前请保留该版本的本地副本，清理 target 会移除缓存。脚本不下载旧版 Chrome，不修改系统浏览器或用户配置。
- 校验 chrome.exe、chrome.dll、DirectWrite 和 18 个字体文件的 SHA-256，检查系统 UI 语言、浏览器区域和实际使用的字体。字体文件由 Windows 提供。两端浏览器视口为 1040 × 1072，devicePixelRatio 为 1，Ruvis 渲染倍率为 1，相当于 96 CSS DPI，不修改系统缩放。
- 先检查 Chrome 全图 RGB 哈希和插件全图一致性，再检查各格的样例顺序、差异像素数、RGB 绝对误差总和及最大通道误差。每格单独限制，不能用其他格的改善抵消退化。App 和 Css 的 56 个样例区域均要求零差异。Webview 的样例外区域保留每张图 1072 像素的独立上限。更新环境或样例时需人工审核参考图和每项阈值，运行测试不会重写锁文件。
- 查看 target/browser-defaults/index.html、regression.json 和 App、Css 下的 report.json 与截图。报告每格比较 220 × 92 像素。环境检查提前中止时请以本次运行日志为准。弹窗和原生表面不在这 56 项中。
- 手动使用 tools/browser-defaults.py 时，--check 启用锁定验证，--strict 要求所有样例区域零差异。不加 --check 时使用系统 Chrome 生成探索报告。baseline.json 仅保留早期数据。

## 多倍率与动态交互

Matrix.rv 是独立的 640 × 384 画布。每档倍率均检查 7 个静态区域和 6 个交互状态，共 39 项。原有 56 项继续以 1× 运行。完整入口 tools/visual-regression.ps1 还运行下方 120 项非对称圆角和 600 项独立随机圆角测试，合计 815 项。结果见 target/browser-defaults/matrix/index.html 及 report.json。

- 1×、1.5×、2× 分别对应 96、144、192 CSS DPI，物理截图应为 640 × 384、960 × 576、1280 × 768。VS Code 每档启动独立宿主，检查嵌入页面的 devicePixelRatio 和实际图片尺寸。
- 字体覆盖 Arial 12、Times New Roman 24 粗体、微软雅黑 18 中英混排、Consolas 16。尺寸覆盖 104 × 32 和 288 × 64。Grid 内嵌两组纵向 Flex，检查不同列宽及子元素居中。
- 首帧检查全部区域。之后点击 A、点击 B、取消 A、用空格键恢复 A、点击禁用项。每步读取三个控件的选中和禁用状态，交互截图只比较对应区域。插件使用 HTML 原生复选框，禁止执行组件脚本。Ruvis 通过 CLI scenario 回放并读取语义树。
- 每格从 320 × 96 CSS 像素四周各内收 4px。matrix-lock.json 按倍率和状态存储 Chrome RGB 哈希以及各端的差异像素数、RGB 绝对误差总和、最大单通道误差。39 个样例在三个对比端的差异上限均为零。每档按物理像素独立比较，不能直接用累计差异像素判断缩放质量。

## 非对称圆角

Corners.rv 固定了原探索测试中 120 组半径和 RGB。原始数据使用 Python random.Random(841)，每项先 sample(range(4, 47), 4) 依次取左上、右上、右下、左下半径，再调用三次 randrange(256) 取颜色。测试直接读取固定文件，不依赖随机序列。

四端都在 1× 下绘制 1216 × 1016 画布。真实 Webview 会按编辑器分栏测量并调整宿主尺寸，校验内部视口与 Chrome 一致，避免不同栅格分块造成取整差异。外围各留 8px，避免 VS Code 分栏边界覆盖内容。12 列 × 10 行没有间距，每个样例完整比较 100 × 100 像素，包含相邻图形抗锯齿的交界。样例按从左到右、从上到下编号 arc0 到 arc119。

corners-lock.json 保存源文件和 Chrome RGB 的 SHA-256，以及每个样例、每个渲染端的差异像素数、RGB 绝对误差总和和最大单通道误差。任一指标增加即报告回归。仅在人工核对参考图及环境之后更新锁定文件。结果位于 target/browser-defaults/Corners/index.html 和 report.json。

### 独立随机圆角

Corners72.rv、Corners96.rv、Corners112.rv 各固定 10 × 10 项，边长 s 分别为 72、96、112px。第二批 CornersExtra72.rv、CornersExtra96.rv、CornersExtra112.rv 使用相同尺寸和布局。两批分别使用 Python random.Random(81623 + s) 和 random.Random(277143 + s)，逐项调用 sample(range(3, s // 2), 4) 和 randrange(1 << 24) 生成四角半径与 RGB。回归时直接读取文件。

四端均保留完整截图，corners72-lock.json、cornersextra72-lock.json 等文件锁定源码和整张 Chrome RGB。逐项比较包含网格及四周 1px 的抗锯齿外沿，外沿归入最邻近的边界格。更外侧 7px 空白可能包含 VS Code 宿主窗口圆角，不参与四端计数。各组报告在 target/browser-defaults 下对应的同名目录。

### 815 项冻结基准

815 个样例在三个对比端均要求零差异。七组圆角的每格预算均为零，`nativePixels` 为空。参考图 RGB 哈希和样例源码哈希保持不变。样例外的 Webview 宿主区域仍单独计数。

### Chrome 159 圆角源码核对

[Chromium 159.0.8154.59 DEPS](https://github.com/chromium/chromium/blob/159.0.8154.59/DEPS) 固定 Skia 提交 `0426edc17189413179d678b2cb18ba27d97a364b`。本机七组圆角截图跟踪已确认 Ganesh 的 FillRRectOp。其他机器和驱动仍需单独确认。

- [Ganesh FillRRectOp](https://github.com/google/skia/blob/0426edc17189413179d678b2cb18ba27d97a364b/src/gpu/ganesh/ops/FillRRectOp.cpp#L878-L904) 先算 u × (u − 2)，再用 fma 加入 v²。宽度有 fwidth 和插值梯度绝对值之和两条路径。SkSL 将比值转成 half 后从 0.5 减去它，再限幅。[PorterDuff 输出](https://github.com/google/skia/blob/0426edc17189413179d678b2cb18ba27d97a364b/src/gpu/ganesh/effects/GrPorterDuffXferProcessor.cpp#L76-L97) 依混合公式选择颜色与覆盖率的组合。
- [GL 能力判断](https://github.com/google/skia/blob/0426edc17189413179d678b2cb18ba27d97a364b/src/gpu/ganesh/gl/GrGLCaps.cpp#L1148-L1156) 对桌面 GLSL 400 和 GLSL ES 320 起启用内置 FMA。[GLSL 生成器](https://github.com/google/skia/blob/0426edc17189413179d678b2cb18ba27d97a364b/src/sksl/codegen/SkSLGLSLCodeGenerator.cpp#L778-L791) 在不支持时生成乘加表达式。[精度修饰符](https://github.com/google/skia/blob/0426edc17189413179d678b2cb18ba27d97a364b/src/sksl/codegen/SkSLGLSLCodeGenerator.cpp#L1532-L1545) 还受强制高精度设置影响。仅凭 SkSL 中的 half 或 fma 无法确定实际舍入次数。
- [Graphite 圆角渲染步骤](https://github.com/google/skia/blob/0426edc17189413179d678b2cb18ba27d97a364b/src/gpu/graphite/render/AnalyticRRectRenderStep.cpp#L488-L496) 调用[独立覆盖率函数](https://github.com/google/skia/blob/0426edc17189413179d678b2cb18ba27d97a364b/src/sksl/sksl_graphite_frag.sksl#L2101-L2180)，涉及边距离、局部坐标梯度与圆角距离。核对后续截图时应先确定实际绘制路径、生成的片元着色器和混合状态，再决定是否修改 Ruvis。

### 圆角路径跟踪

从仓库根目录执行 `target/visual-env/Scripts/python.exe tools/trace_corners.py`。脚本使用锁定的 Chrome，单独启动每个样例组和直角对照组，先绘制空白页，再用 CDP 收集 Skia 事件。圆角截图必须匹配锁文件中的 Chrome RGB 哈希。直角对照仅覆盖 CSS 圆角半径，不修改样例文件。输出位于 `target/round-traces/`，包含 summary.json 和可单独检查的跟踪文件。事件数反映批处理和分块情况，不代表样例数，不作为回归阈值。

本机 Chrome 使用 Intel UHD / ANGLE D3D11，开启 GPU 光栅化，Graphite 关闭。七组圆角均观测到 FillRRectOp，七组直角对照均为零。对应的代码入口包括 [Blink 背景填充](https://github.com/chromium/chromium/blob/159.0.8154.59/third_party/blink/renderer/core/paint/box_painter_base.cc#L1094-L1103)、[GraphicsContext](https://github.com/chromium/chromium/blob/159.0.8154.59/third_party/blink/renderer/platform/graphics/graphics_context.cc#L767-L786)、[Ganesh 选择绘制操作](https://github.com/google/skia/blob/0426edc17189413179d678b2cb18ba27d97a364b/src/gpu/ganesh/SurfaceDrawContext.cpp#L1081-L1106)。

Ruvis 在每个轴上按矩形尺寸归一化半径和半像素外扩量，所有片元使用相同的重心权重平面和原始绕序。角点的隐式函数使用纵向融合乘加。网格顶点颜色使用直接除以 255 的单精度输入，片元输出先截断到混合网格，再按最近偶数转为 8 位。渐变和滤镜仍使用原来的保护位舍入。

### Chrome 圆角着色器与 D3D11 字节码

在 Windows 仓库根目录运行 `target/visual-env/Scripts/python.exe tools/trace_corner_shaders.py`。脚本使用独立的临时测试配置，启用 ANGLE 的 dumpShaderSource 和 dumpTranslatedShaders，核对七张 Chrome 截图哈希，用系统 D3DDisassemble 检查该次测试产生的 GrShaderCache。输出在 `target/round-traces/shaders/`。缓存布局、寄存器和指令可能因版本或硬件改变。若未找到候选程序，stages 或 dxbc 列表会为空。

固定版 Chrome 在本机七组中均产生相同的圆角程序。片元 GLSL ES 采用 highp 坐标和 mediump 覆盖率，翻译后的 HLSL 使用 float。DXBC 先算 u × (u − 2)，再用 mad 加上 v²，接着使用横纵粗导数、绝对值求和、div、add_sat 和颜色乘法。DXBC 允许 refactoringAllowed，不能据此判定 Intel 硬件最终的融合和舍入。直角对照缓存也包含该程序，实际绘制需结合前述预热后的跟踪判断，不能据缓存推断某个像素执行了该程序。

## 默认样式与兼容性

- 0.3.3 插件保留浏览器原生盒模型，窗口按外框确定画布。普通 div、文本输入框和 textarea 默认 content-box，按钮和 select 默认 border-box。普通容器默认允许溢出。需要旧布局时显式声明 box-sizing: border-box 和 overflow: hidden。
- Ruvue 会在作者规则前设置表单字体、内边距、边框和背景。默认输入框的固有尺寸和行内按钮基线按 Windows Chrome 近似，作者可显式覆盖。默认控件外观仍可能有抗锯齿、阴影和文字差异。
