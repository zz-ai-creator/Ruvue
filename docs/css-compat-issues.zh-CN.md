# CSS 通用能力问题记录

以下条目来自六库对照工作树的 Daisy-light/native.log、tools/css-compat/Daisy.rv 与 Chrome 交互记录。在本分支登记为开放问题，未在本轮 M27 复现。不在此排期。

| 编号 | 现象及责任层 | 通用验收 |
|---|---|---|
| CSS-01 | 正 outline-offset 在外部 CSS 警告后跳过，Tab 外环贴边。Ruvis 已收到原生接口需求，Ruvue 待接通计算值及动态更新 | 独立按钮逐边核对偏移、圆角、祖先裁剪、失焦清除及命中不变 |
| CSS-02 | 单控件 Tab 焦点边界仍有差异，需与偏移问题分别定位 | 单按钮分别使用 Tab、Shift+Tab 和鼠标，记录焦点来源、环的内外边界和两档倍率 |
| CSS-03 | translate 独立属性未下发，Chrome 按压时 y 从 60 变为 60.5 | 一般分数位移、恢复、变换组合及命中，分别核对样式和绘制 |
| CSS-04 | text-shadow 缺解析或渲染支持 | 独立文本多层、偏移、模糊和透明度 |
| CSS-05 | inset 阴影非零偏移缺口 | 正负偏移、内裁剪、多层顺序和动态清除 |
| CSS-06 | transition-property 等长属性缺计算与下发 | 与简写的层叠顺序、属性列表配对、中断和恢复 |
| CSS-07 | hover 媒体查询缺独立设备能力判定 | 分开验证设备是否支持悬停和当前输入模态，覆盖触摸与鼠标 |
| CSS-08 | 动态 data-* 属性选择器仅支持有限等值条件 | 存在、等值、前后缀、词匹配及属性增删后的失效范围 |
| CSS-09 | 外部样式中嵌套媒体查询前的声明丢失。prepare 去重键使用共同选择器起点，不能区分同一规则的声明段。六库第六个样本的列方向丢失，check 和 emit 仍成功。CSS 工作树已报告修复，当前分支未复验 | 以 `.x { display:flex; @media(width >= 40rem){color:red} padding:2px }` 跨断点检查前中后声明、顺序与去重，按声明段首字节区分。修复后回归原样本 |
| CSS-10 | Tailwind 5/11、daisyUI 6 的 font/color inherit、文本边框、字体特性与交互外观 | 先记录计算值和下发结果，再核对 Ruvis 文本测量、绘制和状态切换 |
| CSS-11 | 嵌套子代匹配与 @supports 色彩能力判定 | 独立选择器与能力查询对照。亚像素平移沿用 CSS-03 |
| CSS-12 | 外部 CSS 报警混入虚拟基址，Pico 2 文件长 83319 却报 83368 | Ruvue 在映射源文件时还原偏移，检查多文件及多字节字符。CSS 工作树处理中 |
| CSS-13 | 语义标签 `<strong>` 缺少后端映射，阻断编译。六库展示扩展时由 Pico 场景发现，独立复现 `<template><window><strong>Strong</strong></window></template>` 报 `RV9001 Unavailable Ruvis primitive or component strong`。待复验 | 纳入模板功能完整性审计。先核查 Ruvue 标签映射、强调语义及默认相对字重，再对照浏览器检查父级字重、显式 CSS 覆盖、行内混排和无障碍输出。仅在计算值正确但绘制仍有差异时转 Ruvis。保留原标签，展示页 button 用例不覆盖此项 |
| CSS-14 | Pico 的 secondary、outline、contrast 与 disabled 在原生端均呈主色，默认帧 MAE 13.525 | 对比选择器命中、禁用状态、层叠和颜色下发，计算值一致后核查绘制 |
| CSS-15 | Bulma button 与 tag 内边距明显不足，MAE 8.546 | 对照单位解析、简写展开、计算内边距、盒模型与实际内容框 |
| CSS-16 | Tailwind 多按钮排列及字宽偏差，MAE 2.434 | 分离字体和间距计算、文字测量及布局，关联 CSS-10 |
| CSS-17 | VS Code 预览 0.3.3 忽略 `<style src>` 和 `data-theme`。并行工作树 `editors/vscode` 0.3.4 已修复并在本机安装，尚未提交推送 | 支持工作区范围内的本地 CSS、未保存编辑及文件监听。该工作树报告 11 项预览测试、语法检查及六库 HTML 生成验证通过。合入后复验路径边界、主题切换与编辑刷新。原生渲染和像素一致性另验 |
| CSS-18 | 文档根字体栈、相对字号与 Windows 字族选择。Tailwind 首按钮 Chrome 115×36、原生约 123×36。补根字体后 MAE 2.434→0.150，Daisy 曾由 0.930→2.158。14px/600 下首按钮 129 对约 119。Bulma 和 Pure 的 em、百分比、var/calc 需核查 | CSS UI 新缓存复测 system-ui 400/600、Arial 优先 600、ui-sans-serif 回退 600，宽 89/93/90/93，MAE 均 0。合并后按原样验证，分离计算字体与原生选字 |
| CSS-19 | 全帧达标仍有局部差异。Pure Button group 局部 5.380，横排变纵排溢出。Pico 首次 Tab Actions 局部 2.123 | Pure.css 字节 4012 的 display:inline-block，另查行内格式化、border-right、word-spacing 和焦点。保留 examples/css-gallery/README.md 原始样本及分区复测 |
| CSS-20 | html/body 继承和独立布局由 Ruvue 负责。html 125%、body 75%、子项 6rem×2em，Chrome 120×30，原生 72×24。交换源码顺序还可能让父颜色覆盖子颜色 | 关联 CSS UI 工作树 tools/css-compat/DIFFERENCES.md 的 Document root roadmap。CSS UI 并行树已完成 html（:root）→ body → window 分层计算继承、字号和变量，rem 锚定 html。连续直接子代 html > body > window > div 前缀误判已在并行树修复，合并后复测 |

CSS-14～16 来自并行工作树 `examples/css-gallery/gallery.py` 与各 `*.rv` 的展示对照。数值为报告的场景误差，未独立复测，尚未确定根因。先提取通用复现，再按层定位，不以 MAE 替代严格验收。

CSS 并行工作树后续报告，配套新版 Ruvis 后 40/40 浏览器帧、101/101 导入和 11 项样式通过，90 例仍告警。Tailwind 两份各有 34 处解析恢复，daisyUI 主样本 32 条后端告警。普通文字实线边框已接通，CSS-10 继续跟踪圆角、背景层和编辑器排版，CSS-01 跟踪 outline-color 的 currentColor，CSS-06 跟踪时序。发布需同步 TabBoundary、Typography 与 offset API。上述为并行工作树数据，本分支未合入或复验，保留此前失败。

每项先提取无库复现。Ruvue 核查解析、层叠、继承、计算值和绑定，Ruvis 核查布局、绘制和输入。禁止按库或样例特判，禁止以阴影或背景模拟间距。保留原 CSS、模板和严格阈值。通用测试通过后复跑六库工作树中的 `tools/css-compat/run.py` 和 `tools/css-compat/visual.py`，分别登记导入、样式生效、像素差异与未测项。

## 六库工作树补报

最终报告和最小复现见六库工作树 `tools/css-compat/DIFFERENCES.md`。完整六库 101/101 通过，其中 91 例有警告。视觉门禁仍有 6/38 帧失败，不设豁免。

移除补偿后，首轮 38 帧中 5 帧有外环偏移差异（CSS-01，Daisy-light-focus、Daisy-dark-focus、Keyboard-light-first、Keyboard-light-next、Boundary-light-focus）。双控件 Tab 能转移焦点。另有一帧单控件连续 Tab 退出边界差异（CSS-02，Boundary-light-exit）。点击空白失焦用例另行保留。对应工作树的 `tools/css-compat/results/visual/` 保留图像、日志和非零退出结果。

该工作树报告已修复逻辑间距过早按 LTR 展开、声明段去重（CSS-09）和混色端点限制，并新增通用单测。合并后仍需按原标准复核。

## M29 并行证据与排期

以下为 CSS UI 工作树报告，未在 Rust-first 分支合并验收。新缓存 40+4 帧通过，六库 101 个 check/emit 和 11 项样式断言通过。较早一轮 90 例仍有告警。补 body 宿主级联后 Gallery 12/12 达标，Bulma 默认和焦点 MAE 0.149/0.150，Daisy 0.631/0.623，Tailwind 0.150/0.394。保留 CSS-19 局部失败与历史失败。

CSS-20 更新。CSS UI 报告新增 6 帧 Chrome 对照 MAE 均为 0，专项 50/50、Gallery 12/12、六库 101/101 和 11 项样式检查通过。独立盒、边距及背景传播仍未实现，CSS-19 两处局部差异保留。本轮无需新增 Ruvis 接口。Ruvue 在 M29.6 集成前复验根字号、rem、继承覆盖和源码次序，再单列独立盒几何、边距与背景传播。保留原始 CSS、模板和严格阈值。无需先指定容器实现。Ruvis 继续负责通用布局和绘制，只有独立复现证明原生能力缺失时再提出接口需求。

## 动画合并复测

- CSS-21 旧渲染器独立变换复位。cfeb0bd 的 64 帧均达原门限，但旧样式比较遗漏独立变换，离开 active 后矩阵残留。按与新样式相同的方法折算前一状态，保留热更新前的样式来源。`tools/motion/release.py` 在注册表 0.2.1 和本地候选的开发、编译宿主中都得到上沿 12→16→12→12。重新执行 64 帧，Daisy light/dark release MAE 恢复 0.497/0.314，Theme live dark/restored 恢复 0.348/0.461。原断言、CSS 和截图门限不变。
- CSS-22 外部样式中空自定义属性值，以及变量替换后才可确定时长或名称的动画简写仍需独立诊断。CSS UI 的 daisyui.css 报告包含 4629 处 `--page-has-scroll:` 和 4380 处 `var(--page-scroll-lock) set-page-has-scroll forwards`。保留告警，待最小复现核查解析与求值阶段。

## S0～S5 联验记录

- 基线为 83f8b4e，使用注册表 Ruvis 0.2.2。六库原始样式 101 个导入和 11 个效果断言通过。带警告用例 88 → 85，类别 54 → 47，展开事件 13,182 → 9,755。新增可达分支暴露了更多伪元素和强制颜色诊断。见[详细统计](../tools/css-compat/WARNINGS.md)。
- CSS-22 已支持空自定义属性、变量替换后的动画名称和时间计算。原始 daisyUI 中缺少滚动锁定变量时仍保留诊断。未覆盖滚动时间线。
- 保留原始焦点帧。Chrome 禁用动画时会结束有限过渡。原生 Tab 即时帧与推进 1 秒后的 MAE 分别为 Bulma 0.295 / 0.150、Bootstrap 0.537 / 0.162、Pico 0.970 / 0.840。Pure 按钮组局部 MAE 仍为 5.38。全帧过线不代表局部无差异。
- 已向 Ruvis 反馈带模糊和偏移的内阴影、透明命中穿透、文字阴影、下划线偏移和制表位。具体支持边界见[属性范围](css-scope.zh-CN.md)。本分支没有修改 Ruvis。

## 选择器与状态复测（基线 b6dbcfc）

- 原始六库 101 例均通过 check 和 emit，11 项生成样式断言通过。有警告用例从 85 降至 62。展开事件从 9,755 降至 6,265，补齐过滤序号、嵌套关系和前缀匹配后降至 5,260，再补齐后代位置、独立祖先路径及同级条件后降至 4,259。保留嵌套目标的生成内容后降至 4,158，尺寸与字体条件求值后降至 4,098，关系条件的逻辑分支与嵌套排除条件修复后降至 4,000，增加占位符状态后为 3,984，补齐方向选择器后为 3,916，连续状态与嵌套状态叠加后为 3,844，相对条件静态排除后为 3,694，动态否定后为 3,688，多层相对路径后为 3,652，嵌套引用后为 3,628，嵌套同级路径与零权重匹配后为 3,388，阴影颜色和零扩展复位后为 3,387，同级来源逻辑列表后为 3,305，动态空节点关系后为 3,293，逻辑函数内结构判断后为 3,248，单父选择器逻辑引用后为 3,224，多父级引用后为 3,212，焦点复合排除后为 3,188，兄弟来源支持相对条件后为 3,138，紧邻嵌套引用后为 3,126。剩余 42 类，按类别和片段去重为 464 组。主样本 Tailwind 从 32 降至 28，daisyUI 从 3,789 降至 1,121。详见[分类差异](../tools/css-compat/WARNINGS.md)。新进入解析路径的强制颜色和关键帧引用继续保留诊断。aura 中的 `animation:inherit` 在此分支仍被误诊为未定义动画名。主线开发分支已报告修复，尚未合入此工作树。
- 69 帧 Chrome 对照通过，原生帧与主线基线逐像素相同。Gallery 12 帧即时和 6 帧稳定态通过。Pico 首次 Tab 整帧 MAE 仍为 0.970，Actions 行从 2.605 变为 2.606，稳定态整帧从 0.840 降至 0.624。Pure 按钮组局部 MAE 仍为 5.38。未修改阈值。
- 两种宿主均验证混合态、序号、焦点移入和移出、主题偏好、Tailwind 官方生成的关系变体以及释放后的变换复位。独立生成内容探针比较初始、聚焦、失焦时两个装饰色块的像素掩码，并检查真实子元素尺寸和生成文字的两种墨色。该探针不评估字形逐像素一致性。
- 生成盒仍需验证命中穿透与辅助技术遍历。已请 Ruvis 对照原有输入能力缺口评估。多层背景、模糊内阴影、复杂行内格式化和设备环境条件继续保留差异。

- 过滤序号对照以同一份模板和样式验证 Chrome 与两个宿主，初始、勾选、复位各检查四个按钮的精确宽高。重叠过滤条件只计一次。Pico 新命中的背景附着与滚动行为重置声明仍有诊断，Gallery 图像相较上一轮无新增差异。
- 新增官方 CLI 独立样本，Chrome 与双宿主逐步核对 peer 勾选、键盘焦点、group 内焦点转移及离开后的精确尺寸。新增命中的 isolation 和强制颜色条件仍保留警告。
- 尺寸和系统字体的 60 条特性查询警告消失，表示能够判断当前能力。stretch、厂商填充尺寸和单关键字系统字体简写仍不可用。强制颜色环境、制表宽度、词间距和单词内换行已反馈 Ruvis。
- 逐文件按偏移和出现次数对比，较 b6dbcfc 减少 6,934 条并新增 305 条。Tailwind 的 28 条中有 21 条涉及背景幕布或浏览器控件伪元素。关系测试以 Tab 和空格键逐步核对直接子元素、嵌套复选框、过滤序号及取消勾选后的尺寸。
- 编辑器占位符新增两组独立对照，初始、聚焦、输入、清空、失焦五步均核对正文及占位符颜色。两宿主文字裁剪逐像素一致。官方 Tailwind CLI 样本与 Chrome 的文字裁剪 MAE 依次为 0.7342、0、0、0、0.7342。手写 Arial 36px 粗体样本的文字整体低 1px，MAE 依次为 3.8581、5.6473、5.6442、5.6473、3.8581。已向 Ruvis 反馈，没有平移图像或补偿坐标。六库原始警告事件未变。
- 计算值回归用例对比原程序和新程序。勾选前按钮为 82×34，勾选后缺失的字号继承 20px，6em 宽度为 120px，循环变量使最大宽度解除，显式回退将高度设为 42px。取消勾选后恢复 82×34。正文颜色和字号随之恢复，check 和 emit 各保留四条诊断。普通元素的透明度仍执行严格范围检查。
- 按完整媒体查询复核，24 条 print 分类实际均为包含 forced-colors 的列表。强制颜色共涉及 528 条，悬停与指针能力共涉及 52 条，二者合计 580 条。保留原首分支分类以便和主线对照。

### S0～S5 验收边界

统一入口为 [verify.py](../tools/css-compat/verify.py)，运行方法见[六库回归说明](../tools/css-compat/README.md)。工作树的原始输入、诊断分类和绘制结果分别验收。

| 阶段 | 可复测证据 | 剩余边界 |
|---|---|---|
| S0 结构选择器 | 编译器正反例、relations.py 的过滤序号、祖先路径、直接子元素与后代 | 多组逻辑列表的笛卡尔积、连续同级组合和部分嵌套路径仍有限制 |
| S1 状态传播 | relations.py 和 states.py 的勾选、混合态、焦点转移、条件挂载和回退 | 关系槽位有上限。未映射的表单有效性、顶层弹出状态仍有诊断 |
| S2 条件规则 | 媒体列表、宽度边界、主题偏好、选择器与尺寸特性测试 | 强制颜色、指针能力、容器查询及部分作用域规则仍有诊断 |
| S3 生成内容 | generated.py 的色块掩码和真实子节点尺寸、placeholder.py 的编辑器输入与清空 | 不能据此推断控件内部伪元素、计数器、完整行内排版或命中穿透 |
| S4 计算值和映射 | computed.py 的变量回退、继承、字号和几何，relations.py 的逻辑尺寸重置 | 空值类型错误、复合背景、部分字体指标及非横向书写仍有限制 |
| S5 官方产物与回归 | 官方 CLI 固定哈希，六库、Chrome、Gallery、原生交互和双方宿主测试 | 通过的导入用例不代表每条规则都有对应节点，视觉结果只覆盖已测帧 |

### 编辑器状态与浮动标签

- [独立对照](../tools/css-compat/floating.py)直接加载 daisyUI 5.8.3 的 components/label.css，校验原件和测试后文件哈希。五帧分别为空值、聚焦、输入后失焦、再次聚焦并清空、空值失焦。Chrome 与双宿主分别核对标题和提示文字是否可见。软件渲染五帧相对 Chrome 的整帧 MAE 依次为 0、0.6358、0.0797、0.6358、0。没有按误差反推新阈值。
- [关系用例](../tools/css-compat/relations.py)验证键盘输入、删除、空格、无占位符输入框、文本域以及直接子元素和兄弟节点。RVUI v3 关系记录仍为四列，状态列位 8 表示占位符显示。对于类型 0–4 和 15–17，状态列位 9–17 表示排除状态，类名列位 0–7 表示排除局部类，原有位 13–20 表示必需类。旧读取端拒绝带新位的记录。新增测试验证二进制往返并拒绝状态列位 18 和类名列位 8。文件头标志未占用新位。
- 保留控件内部伪元素、文字背景与圆角、指针穿透、部分过渡和 RTL 条件的诊断。没有用 aria-invalid 推断浏览器的约束有效性。浮动标签的文字左缘与 Chrome 相差 1px，已反馈 Ruvis。主指针精度和悬停能力也已交由 Ruvis 评估。

- 关系选择器新增动态否定测试。Chrome 和两个宿主先后验证初始、聚焦、勾选、取消勾选和两次焦点转移。每步分别检查直接子元素否定状态、后代类名与焦点排除、过滤序号的实际尺寸。

### 零宽变换按钮的独立失败用例

运行 `python tools/css-compat/filter.py <cli> --browser <chrome>`。脚本校验 daisyUI 5.8.3 原始 filter.css 的 SHA-256。Chrome 中重置按钮初始隐藏，勾选后显示，取消后隐藏。Ruvis 0.2.2 的两个宿主均在首帧软件截图时因 ui/paint.rs 的祖先 local 为空而崩溃。此用例在常规回归之外，失败以非零状态退出。另有 visibility:hidden 和离散过渡诊断，不能认定该组件已还原。

最小模板为 `<template><window width="400px" height="200px"><button style="width:0;padding:0;border-width:0;scale:0">Reset</button></window></template>`。场景只含 `[{"screenshot":"minimal.png"}]`。共享宿主中 scale:0.5 仍复现，保留默认边框则不复现。已通知 Ruvis 和 Ruvue。未在编译器改写宽度、缩放或绘制条件。

CSS-25 候选结果由 Ruvue 联测反馈。Ruvis 本地工作树的共享宿主三档零宽及原版筛选组件九步未崩溃，三帧相对 Chrome 的 RGB 差异像素数为 0、439、0，选中态最大通道差 255，差异范围 [1,0,72,21)。保留此差异。该结果不覆盖注册表版本，也不代表候选的双宿主验收完成。

### 双宿主执行路径复核

早期含 Rust 模型的测试只设置 RUVUE_DEV_HOST，实际可能两次启动同一 rust-view。此类历史运行不能单独证明双宿主覆盖。[执行检查](../tools/css-compat/native_hosts.py)对含 Rust 模型的用例改用开发视图和 --release 静态生成，验证 CLI 返回 rust-view、static-rust 以及不同的可执行文件路径。无脚本用例核对 shared 和 compiled。

CSS-25 独立复验使用同一 CLI 与隔离缓存，候选 paint.rs 的 SHA-256 为 `7378e449d566c61da836f8dbf9f6f84c5de08d7f5df8690eab31a67826bb9316`。原版 filter.css 两种执行路径均通过九步，三帧 RGB 在原生两端逐像素一致，相对 Chrome 的差异像素数为 0、439、0。选中态标记色像素为 Chrome 597、原生 725，保留最大通道差 255 及原有 visibility 和 transition 诊断。注册表 0.2.2 在开发视图和静态生成两条路径仍于首帧崩溃。

### 多层相对选择器

[关系测试](../tools/css-compat/relations.py)用六个键盘状态检查同级分支隔离、四层直接子元素、跨层后代、末位序号和取消勾选。RVUI v3 新增关系记录 `[bit,30,dependency,0]`，后缀必须引用一个较低的关系位。每节点最多十组记录，每组允许一个序号、64 个过滤条件和一个依赖。旧读取端会拒绝新类型。编译器对无法表达的路径保留诊断。

### Drawer 根变量与键盘焦点

[Drawer.rv](../tools/css-compat/Drawer.rv) 直接导入 daisyUI 5.8.3 原版 drawer.css。模型切换后，`:where(:root:has(&:checked))` 写入空自定义属性。探针用同一个 calc 表达式区分空值与缺失，Chrome、rust-view 与 static-rust 均为 160 → 120 → 160 px。另用内外两个复选框验证嵌套父路径，确认 `:where()` 不会覆盖更高权重的根声明。该测试不证明抽屉布局与滚动锁定完整可用。

对 [states.py](../tools/css-compat/states.py) 追加 `--drawer-focus`，要求 Tab 直接聚焦原版零尺寸控件并以空格切换。Chrome 通过，注册表 Ruvis 0.2.2 两端均失败。最小模板中，`<input type="checkbox" style="width:0;height:0;appearance:none" aria-label="Toggle" v-model="state"/>` 后接普通按钮，原生首个 Tab 跳至按钮。已通知双方核查零面积布局盒的焦点资格和测试标签查找，保留原尺寸及 position:fixed 诊断。

[DrawerSide.rv](../tools/css-compat/DrawerSide.rv) 单独验证原版 `:where(&:checked ~ .drawer-side)` 及其子节点样式。三帧标记色面积在 Chrome、rust-view 和 static-rust 均为 0、6144、0，原生两端 RGB 一致。相对 Chrome 整帧差异像素为 60、4224、148。打开时色块均为 96×64，Chrome 左上角 (0,0)，原生 (0,22)。保留 position:fixed、visibility、pointer-events、100dvh、离散过渡等诊断。未调整坐标。面积和尺寸断言用于判断状态生效，位置差异另报。

### 阴影颜色和外扩边角

[阴影对照](../tools/css-compat/shadows.py)以 96×48 方角面板验证省略颜色、currentColor、内阴影复位和继承色回滚。勾选前、勾选后、取消后三帧对照 104×56 区域，两个宿主均与 Chrome RGB 完全一致。独立追加 `--spread` 改用 4px 外扩时，每帧四角合计差 32 像素，保留零容差失败，已通知 Ruvis 和 Ruvue。Pure 模糊内阴影和 daisyUI 偏移内阴影仍超出现有接口范围。

### 同级状态列表和 Swap

[四帧对照](../tools/css-compat/siblings.py)直接加载原版 swap.css，核对无关复选框、目标复选框及取消勾选后的行为。Chrome、rust-view 和 static-rust 的开关色块均为 512 像素，生成装饰仅在目标勾选时出现 192 像素，后续同级内容从 128 增到 384 像素再恢复。

普通父容器中的 inline-grid 尚未生效，原生两个图案不会占据同一个网格位置。追加 `--strict` 检查全图时，相对 Chrome 的四帧差异像素为 1024、1024、896、1024。仅改变父容器格式化上下文的 `--flex --strict` 对照四帧均为零。已通知 Ruvis 和 Ruvue，未在产品代码转换父容器或修正坐标。

动态空节点关系覆盖条件子节点插入与撤销。原版 daisyUI 的 Tooltip 嵌套选择器减少 12 条重复诊断，尚未验证完整提示框的显示、定位与交互。独立用例在 Chrome、开发视图及静态生成宿主中检查按钮尺寸 120×36 → 80×48 → 120×36，保留生成内容，容差为零。

逻辑函数内的结构条件复用已有位置查询。独立交互用例加入 :not(:empty)、:is(:only-of-type) 和 :where(:only-child)，检查文本按钮、同级异类元素和条件子节点变化。原始样本的 45 条诊断减少涉及 daisyUI、Bulma 和 Pico，不能据此推断三个库的完整组件均已还原。

单父级嵌套逻辑引用消除 daisyUI OTP 的两种结构否定写法共 24 条展开诊断。独立用例用后置竞争规则验证祖先优先级、首中末项宽度和按下释放时的高度变化。Menu 的同类状态规则有四个父选择器，当时仍保留诊断。

同作用域父级列表的内外两处引用均采用最高优先级。原版 Menu 的 `&:not(&:active)` 减少 12 条诊断。另一个独立缺陷是语义标签未采用对应布局盒的可见溢出和内容盒默认值，导致 li 裁掉按钮阴影。统一按 layout_tag 计算后，显式 overflow 和 box-sizing 仍可覆盖。

[Menu 联测](../tools/css-compat/menu.py) 直接导入校验哈希的 daisyUI 5.8.3 menu.css。测试模板指定主题变量和按钮尺寸，使用原始 ul、li、button。初始、悬停、按下和释放四帧的两种宿主 RGB 全图相等，按钮下方整个区域与 Chrome 逐像素相同，阴影按下消失、释放恢复。附加 `--strict` 全图比较失败，每帧 902 个差异像素均在 [8,8,128,48) 内，外缘两像素区域 624 个，内部文字区域 278 个。左边框 (8,20) 灰阶在 Chrome 从 168 变为 84 再恢复，原生保持 118。保留差异，未调整阈值或模拟浏览器外观。

Ruvis CSS-35 / Ruvue CSS-32 普通容器焦点。嵌套的 :focus 和 :focus-within 可以跟随复合否定条件，原版 daisyUI Collapse 减少 24 条解析诊断。普通按钮的 tabindex、id、aria-current、aria-label 与焦点、祖先状态及排除条件已加入独立测试。[原版 Collapse 复现](../tools/css-compat/collapse.py) 保留 div tabindex="0"，Chrome 两次 Tab 的内容色块像素为 0 → 1120 → 0。两种原生执行路径均在编译阶段报 RV9001，未进入绘制。Ruvis 已确认 0.2.2 和候选 14f447e 的 Group 无顺序及程序焦点资格。Ruvue 另行确认 tabindex 为 0 或 -1 的独立普通容器均报 RV9001。独立保留失败，不代换标签、角色或点击事件。

[Tabs 联测](../tools/css-compat/tabs.py) 使用原版 tab.css，显式 span 标题用例检查标签内 checkbox 对相邻面板的控制。Chrome 与两种原生宿主三帧 RGB 相同，内容色块像素 0 → 1120 → 0。保留 appearance、order 和变量等未支持项的诊断，未覆盖全部 Tabs 变体。独立参数 `--mixed` 使用控件后直接跟文本的模板，Chrome 三态正常，原生两路径均报 RV9001，混排缺口已通知双方。

[Progress 联测](../tools/css-compat/progress.py) 使用原版 daisyUI 5.8.3 progress.css。修复缓存复用时遗漏 CSS 属性、宿主默认值误命中以及背景 currentColor 混色后，双宿主整帧一致，轨道背景与 Chrome 相同，整图差异由 3840 降到 1920 像素。附加 `--strict` 仍失败，差异范围 [0,24,160,56)。0%、50%、100% 的前景像素分别为 Chrome 0/640/1280，原生 0/0/0。Ruvis 0.2.2 的 set_progress 提供数值及系统外观，appearance:none 后未复现填充伪元素。该缺口已通知双方。不确定进度状态单独验证，外部未支持的 background-position-x 关键帧按本地字节 12739 诊断，不计为支持动画。

### 输入框方向与混合尺寸

- 原版 daisyUI input.css 使用 `input&` 和 `clamp(3rem,20rem,100%)`。400px 视口下，两个输入框均声明 RTL。邮箱按库规则改为 LTR，普通文本保持 RTL。Chrome 与两宿主的起点分别为 24、0，宽度由 176 恢复到 320。独立关系用例另测 240、400 两档窗口和覆盖规则。
- `tools/css-compat/input_direction.py` 保留整帧双宿主一致性和中心行填充断言。`--strict` 对 Chrome 仍差 1,348 像素，其中上下各 624 像素缺少偏移内阴影。Ruvis 0.2.2 的接口仅传扩展量与颜色，已通知双方并保留警告。其余 100 像素未归因。
