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
| CSS-19 | 全帧达标仍有局部差异。Pure Button group 局部 5.380，横排变纵排溢出。独立 CSS 审计分支 1ea412e 报告补齐边框后局部 MAE 5.412，y=420 时 Chrome 分隔线 x=287/362，原生 x=307。后续独立分支 codex/css-html-s0-s5 报告原子行内盒布局将该局部 MAE 降至 0.003，整帧 1.288→0.211、聚焦 1.290→0.213。以上为分支数据，尚未在事件分支复验。Pico 首次 Tab Actions 局部 2.123 | Pure.css 字节 4012 的 display:inline-block，另查行内格式化、border-right、word-spacing 和焦点。保留 examples/css-gallery/README.md 原始样本及分区复测 |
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

- 原始六库 101 例均通过 check 和 emit，11 项生成样式断言通过。有警告用例从 85 降至 62。展开事件从 9,755 降至 6,265，补齐过滤序号、嵌套关系和前缀匹配后降至 5,260，再补齐后代位置、独立祖先路径及同级条件后降至 4,259。保留嵌套目标的生成内容后降至 4,158，尺寸与字体条件求值后降至 4,098，关系条件的逻辑分支与嵌套排除条件修复后降至 4,000，增加占位符状态后为 3,984，补齐方向选择器后为 3,916，连续状态与嵌套状态叠加后为 3,844，相对条件静态排除后为 3,694，动态否定后为 3,688，多层相对路径后为 3,652，嵌套引用后为 3,628，嵌套同级路径与零权重匹配后为 3,388，阴影颜色和零扩展复位后为 3,387，同级来源逻辑列表后为 3,305，动态空节点关系后为 3,293，逻辑函数内结构判断后为 3,248，单父选择器逻辑引用后为 3,224，多父级引用后为 3,212，焦点复合排除后为 3,188，兄弟来源支持相对条件后为 3,138，紧邻嵌套引用后为 3,126，同级来源位置条件后为 3,114，占位符伪元素别名后为 3,036，多父级相对引用后为 3,024，布尔 ARIA 关系条件后为 3,022，逻辑主体与同级位置否定后为 3,008，普通文字边框圆角后为 3,002。剩余 40 类，按类别和片段去重为 429 组。主样本 Tailwind 从 32 降至 28，daisyUI 从 3,789 降至 1,101。详见[分类差异](../tools/css-compat/WARNINGS.md)。新进入解析路径的强制颜色和关键帧引用继续保留诊断。aura 中的 `animation:inherit` 在此分支仍被误诊为未定义动画名。主线开发分支已报告修复，尚未合入此工作树。
- 69 帧 Chrome 对照通过，原生帧与主线基线逐像素相同。Gallery 12 帧即时和 6 帧稳定态通过。Pico 首次 Tab 整帧 MAE 仍为 0.970，Actions 行从 2.605 变为 2.606，稳定态整帧从 0.840 降至 0.624。Pure 按钮组局部 MAE 仍为 5.38。未修改阈值。
- 两种宿主均验证混合态、序号、焦点移入和移出、主题偏好、Tailwind 官方生成的关系变体以及释放后的变换复位。独立生成内容探针比较初始、聚焦、失焦时两个装饰色块的像素掩码，并检查真实子元素尺寸和生成文字的两种墨色。该探针不评估字形逐像素一致性。
- 生成盒仍需验证命中穿透与辅助技术遍历。已请 Ruvis 对照原有输入能力缺口评估。多层背景、模糊内阴影、复杂行内格式化和设备环境条件继续保留差异。

- 过滤序号对照以同一份模板和样式验证 Chrome 与两个宿主，初始、勾选、复位各检查四个按钮的精确宽高。重叠过滤条件只计一次。Pico 新命中的背景附着与滚动行为重置声明仍有诊断，Gallery 图像相较上一轮无新增差异。
- 新增官方 CLI 独立样本，Chrome 与双宿主逐步核对 peer 勾选、键盘焦点、group 内焦点转移及离开后的精确尺寸。新增命中的 isolation 和强制颜色条件仍保留警告。
- 尺寸和系统字体的 60 条特性查询警告消失，表示能够判断当前能力。stretch、厂商填充尺寸和单关键字系统字体简写仍不可用。强制颜色环境、制表宽度、词间距和单词内换行已反馈 Ruvis。
- 逐文件按偏移和出现次数对比，较 b6dbcfc 减少 7,062 条并新增 309 条。Tailwind 的 28 条中有 21 条涉及背景幕布或浏览器控件伪元素。关系测试以 Tab 和空格键逐步核对直接子元素、嵌套复选框、过滤序号及取消勾选后的尺寸。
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

早期 [Progress 联测](../tools/css-compat/progress.py) 使用原版 daisyUI 5.8.3 progress.css。修复缓存复用时遗漏 CSS 属性、宿主默认值误命中以及背景 currentColor 混色后，双宿主整帧一致，轨道背景与 Chrome 相同，整图差异由 3840 降到 1920 像素。附加 `--strict` 仍失败，差异范围 [0,24,160,56)。0%、50%、100% 的前景像素分别为 Chrome 0/640/1280，原生 0/0/0。Ruvis 0.2.2 的 set_progress 提供数值及系统外观，appearance:none 后未复现填充伪元素。该缺口已通知双方。不确定进度状态单独验证，外部未支持的 background-position-x 关键帧按本地字节 12739 诊断，不计为支持动画。

### 输入框方向与混合尺寸

- 原版 daisyUI input.css 使用 `input&` 和 `clamp(3rem,20rem,100%)`。400px 视口下，两个输入框均声明 RTL。邮箱按库规则改为 LTR，普通文本保持 RTL。Chrome 与两宿主的起点分别为 24、0，宽度由 176 恢复到 320。独立关系用例另测 240、400 两档窗口和覆盖规则。
- `tools/css-compat/input_direction.py` 保留整帧双宿主一致性和中心行填充断言。`--strict` 对 Chrome 仍差 1,348 像素，其中上下各 624 像素缺少偏移内阴影。Ruvis 0.2.2 的接口仅传扩展量与颜色，已通知双方并保留警告。其余 100 像素未归因。

### 同级位置条件与下拉菜单重新显示

- 同级来源的结构位置按已挂载的元素计算，复用关系依赖。单独测试前置元素插入和移除、相邻和后续同级匹配、点击与 Tab 焦点切换。
- 原版 daisyUI dropdown.css 的隐藏元素重新显示时，旧样式虽有计划，实际过渡时钟已经清空。原生此前六帧始终透明。重新写入目标效果后，初始、悬停、按下、松开、移出、键盘切换六帧菜单填充像素为 0、3200、3200、3200、0、3200。两宿主整帧一致，按钮下方与 Chrome 逐像素一致。触发按钮的文字、背景仍有差异，保留 `dropdown.py --strict`。未据此声称支持离散过渡、起始样式或中间帧一致。

### 占位符别名

- 双冒号前缀伪元素减少 78 条警告，涉及 26 个不同选择器，无新增警告。单冒号的旧式状态选择器仍有 72 条警告。选择器可解析不代表 select 已支持占位符绘制。
- 在实际输入框上验证初始、聚焦、输入、清空、失焦五个状态。三个别名在两宿主共 30 张原生截图均与各自的标准写法逐像素相同。Chrome 直接运行 WebKit 写法，Mozilla 与 Microsoft 用标准规则作为浏览器参照，未验证对应浏览器引擎。

### 弹窗根变量与零尺寸焦点

- `relations.py` 直接导入原版 daisyUI modal.css。共享模型更新零尺寸复选框后，嵌套 `:root:has(&)` 通过同级条件更新根变量。空值抑制回退，Chrome 与两种宿主的独立按钮宽度均为 120→100→120。此项只验证变量传播。
- `--modal-focus` 保留原始零尺寸控件的 Tab、空格操作。Chrome 第四步为 100，注册表 Ruvis 0.2.2 两宿主均为 120。已通知双方。固定定位、可见性和指针行为的差异仍保留诊断。

### 计算值为空与警告复核

- Bootstrap 两份样式的高度、字体族共四条警告改为变量替换后计算值为空，总量未变。已定义的空变量阻止回退。若最终声明为空，外部 CSS 在已有重置路径上按 unset 处理，严格样式保留报错。独立测试覆盖高度恢复 auto、字体族继承、字号参与 em 计算和取消勾选后的恢复。
- `tools/css-compat/warning_capabilities.py` 从校验过 SHA-256 的样式按字节偏移提取完整选择器和媒体列表，逐用例核对旧分类计数。当前 3,002 条按首要排查方向分为 60 组，其中弹出层状态 540、强制颜色 528、文件控件 272。同一分支可能有多项限制。分类报告保留原始证据，不能据此推算视觉还原率。

### 布尔 ARIA 绑定与错误提示

- 原版 daisyUI validator.css 根据子控件 aria-invalid 的变化更新错误色。Chrome 和双宿主的指示色均为蓝→红→蓝，原生整帧一致。严格对照保留后两帧复选框区域差异。
- `validator.py --hint` 另测同级提示文字。双宿主前景色均通过，正常状态下仍绘制应隐藏的文字，首次差异矩形为 [0,107,25,117)。保留 visibility 诊断和失败断言，已通知双方。未从 ARIA 状态推断表单有效性。

### 逻辑主体与同级位置否定

- daisyUI 菜单的 `:is(&,& :is(ul,menu)):has(>li>details[open])` 通过解析。独立 Chrome 与双宿主测试使用普通容器和勾选状态验证内外层路径、范围隔离、权重和复位。原始 details 标签仍报不可用，已通知主线登记，未验证整套折叠菜单行为。
- Bootstrap 按钮组的 `:not(.btn-check:first-child) + .btn` 通过解析。独立测试覆盖类名变更、挂载位置变更和缺少前置元素。以上共减少 14 条，无新增警告。

### 普通文字边框圆角

- 两宿主将文字框的实际四角半径传入 Decoration。样式表、动态半径和逻辑角的优先级使用同一物理角映射。普通文字没有独立背景填充路径，保留原诊断。
- `text_corners.py` 对照 120×48 文字框和面板，实线边框 4px。两宿主整帧一致，文字框与面板的角区域一致。样式表三帧与 Chrome 相差 276、92、276 像素，`--bound` 三帧相差 276、0、276 像素。非对称圆角保留 `--strict` 失败复现，已通知双方。

### 本轮 S0～S5 复核（0a84365）

以 b6dbcfc 为基线。按 warning_capabilities.py 的 capability 首段汇总。后两列只统计主样本，六库列包含变体。40 个诊断类别和 60 个排查组采用不同分组维度，不能相减。

| 排查方向 | 组 | 六库事件 | Tailwind | daisyUI |
|---|---:|---:|---:|---:|
| selector 控件部件与状态等 | 22 | 2104 | 25 | 744 |
| environment 强制颜色与输入设备 | 2 | 580 | 0 | 289 |
| parse 条件与注册规则等 | 5 | 89 | 0 | 32 |
| value 变量、表达式与动画引用 | 3 | 62 | 0 | 18 |
| style 属性与目标节点映射 | 27 | 163 | 3 | 17 |
| review 文字背景绘制 | 1 | 4 | 0 | 1 |
| 合计 | 60 | 3002 | 28 | 1101 |

后续按可验证性安排。先在主线集成后复核动画引用，逐项区分变量无效、缺少布局上下文和目标节点不支持绘制。再单独验证作用域根、嵌套边界与同级联优先级下的作用域接近度。容器查询还需尺寸变化后的重新求值。普通容器焦点等待 Ruvue CSS-32 和 Ruvis CSS-35，保留 RV9001。

daisyUI 的两条 @property 仍未实现。--aura-angle 不继承，初值 0deg，驱动圆锥渐变。--radialprogress 继承，初值 0%，由数值计算百分比，参与过渡、圆锥渐变与遮罩。后续应独立验证注册类型、无效值回退、继承和插值，再验收渐变与遮罩。跳过注册或只写入初值均不能代表组件生效。

## CSS-23 动画简写的 CSS 全局关键字（独立复现已修复）

CSS UI 在 daisyUI aura 中发现。Ruvue 5b0e220 独立复现无需第三方库。在 Rust 组件的 window 中放置 `<div class="a"/>`，内嵌 `.a{animation:inherit}`。运行 `ruvue check App.rv --fast --json` 报 `Expected a keyframes name in the same style scope`。换成同内容的外部 test.css，普通检查成功但在字节 3 告警并跳过声明。内嵌 initial、unset、revert、revert-layer 同样失败。对照 none 通过，未定义名称 absent 被拒绝。

排入下一轮通用动画级联修复，优先于增加动画属性。首个失败点在 ruvue-compiler/src/css.rs 的关键帧关联阶段。先识别整条声明的全局关键字，再由 Ruvue 级联和计算值处理继承、初始值与回退。检查变量替换、长属性覆盖和层顺序。暂未定位到 Ruvis 绘制问题。

验收保留外部原样式与未知名称诊断。对照父级有动画和无动画、根节点、不同级联层及非法混合值，在静态与动态宿主核对计算结果、独立时间线和实际帧。仅消除告警不足以判定通过。

修复后，内嵌和外部 animation:inherit 均不再误报。animation_global_keywords_resolve_before_keyframe_lookup 覆盖根级初始值、父级仅声明时长、变量回退、长属性覆盖、跨层回退与非法混合值。使用 Pillow、Playwright 和本机 Chrome 运行 `python tools/motion/wide.py target/debug/ruvue.exe`，0、500、1000 ms 每点五张 Chrome 图稳定，两种 Rust 宿主共六张整图 RGB 零差。500 ms 三行左沿为 50、40、60 px。仅对上述样本验收，未复测并行分支的完整 aura 页面。

## CSS-24 HTML 弹出层触发和打开状态（开放）

CSS UI 分支 e516942 在属性选择器解析中识别 popovertarget。现有 Ruvue 弹层由 dialog 的 v-model 驱动，支持 popover="auto" 或 "hint"。属性选择器能参与排除匹配，不能据此认定普通 HTML 元素已具有弹出层行为。

在 6cd70aa 的 Rust 空状态窗口中分别运行 `ruvue check App.rv --fast --json`。三个独立样本均未通过。

- `<div id="p" popover="auto">Panel</div>` 报未知属性 popover。
- `<button popovertarget="p">Open</button><div id="p">Panel</div>` 报未知属性 popovertarget。
- 普通 div 配内嵌样式 `div:popover-open {color:red}` 报无效 CSS 规则或声明。

排入下一轮模板交互工作。先由 Ruvue 验证目标 ID 解析、初始隐藏、按钮激活与关闭、Escape、外击、焦点和卸载。再将实际打开状态接入选择器失效和重算。双宿主与浏览器分别对照静态属性匹配、打开行为及关闭后样式恢复，保留原有 dialog 回归。尚未确认需要新增 Ruvis 接口。

## CSS-25 零尺寸变换祖先导致软件绘制崩溃（P0，本地候选通过，注册表仍受影响）

在隔离目录复制 CSS UI 的原版 daisyUI 5.8.3 filter.css 场景，仅重定向截图路径。用 CSS 分支 negated/ruvue.exe、注册表 Ruvis 0.2.2 和 RUVUE_DEV_HOST=required 执行 test。首张 empty.png 尚未写出即报 RV0001，ui/paint.rs:1868:45 读取变换祖先的 a.local 时 unwrap 到 None。已交 Ruvis 核查零尺寸布局、变换、裁剪与子节点收集。

独立复现无需第三方样式、脚本或输入。保存为 Zero.rv，steps.json 只含 `[{"screenshot":"minimal.png"}]`。分别设置 RUVUE_DEV_HOST=required 和 off，运行 `ruvue test Zero.rv --scenario steps.json --json`。

~~~html
<template><window width="400px" height="200px"><button style="width:0;padding:0;border-width:0;scale:0">Reset</button></window></template>
~~~

两个宿主在 scale 为 0、0.5 时均崩溃，1 时正常。required 单独 scale:0 或保留默认边框未触发。修复后保留这些对照并增加零高、父子变换和裁剪测试，再用原版样式复测初始、勾选、取消。禁止在上层改尺寸或移除变换掩盖故障。

联验采用 CSS 分支 negated/ruvue.exe、隔离缓存与显式 --ruvis-path。Ruvis 工作树基于 29a04d6，paint.rs SHA256 为 7378e449d566c61da836f8dbf9f6f84c5de08d7f5df8690eab31a67826bb9316。Ruvis 随后将修复提交为 5b0243cb59d811d937ffee56e5d791dca1b8e8aa，14f447e 仅清理 ui/reuse.rs。按报告 execution 字段复核，Zero.rv 在 required 和 off 下分别为 shared、compiled，均通过零宽三档。原版 filter.css 的 App.rv 在两个设置下均为 rust-view，各通过九步，不能算作两种执行路径。六对 PNG 字节相同。对照 CSS UI 保存的 400×200 Chrome 三态，初始和取消整图 RGB 零差，选中态仍有 439 个像素不同，通道峰值 255，范围 [1,72) × [0,21)。保留失败，不据此判定原因。两条 CSS-26 警告仍在。原始报告位于本地 target/css25/candidate，摘要见 target/css25/comparison.log。待正式依赖复测。

## CSS-26 可见性与离散过渡（开放）

同份外部样式分别在字节 600 跳过 visibility:hidden，在字节 231 跳过含 visibility .1s allow-discrete 的多属性 transition。零尺寸独立样例已排除两条声明为崩溃必要条件。

补充原版 daisyUI validator.css 复现。CSS 分支 `tools/css-compat/validator.py --hint` 动态切换 aria-invalid。CSS UI 报告提示文字颜色与 Chrome 一致，但正常状态下 visibility:hidden 的 Hint 仍被绘制。复算 target/css-validator-hint 三帧截图，required 与 off 逐帧 RGB 相同，首帧相对 Chrome 的差异矩形为 [0,107,25,117)，落在原严格断言区域内。未重跑宿主。Ruvis 0.2.2 的 accessibility_hidden 和 overflow_visible 各自控制无障碍暴露和溢出，均无法表达完整可见性语义。不得用 opacity 或 display:none 补偿。

- P1 先核对 visibility 的继承、子项 visible 覆盖、保留布局、绘制、命中、焦点和无障碍树，再确定 Ruvis 接口需求。
- P2 单独接入 transition-behavior 与 allow-discrete 简写，验证 visibility 在起止边界的切换、反向、中断和减弱动画。同步检查同一列表中的连续属性。以浏览器冻结时间及双宿主实际帧复验，保留原始警告与失败记录。

## CSS-27 零面积复选框的键盘操作与焦点断言（P1，开放）

daisyUI 5.8.3 drawer.css 暴露此问题。独立样例 Zero.rv 不依赖外部 CSS。

~~~html
<template><window width="400px" height="240px"><input type="checkbox" style="width:0;height:0;appearance:none" aria-label="Toggle" v-model="state"/><button>Next</button></window></template>
<script lang="rust">type State=bool;</script>
~~~

CSS UI 报告 Chrome 首次 Tab 聚焦 Toggle，Space 切换。注册表 Ruvis 0.2.2 的 rust-view 和 static-rust 均跳到 Next。Ruvue 本地 rust-view 独立执行 `ruvue test Zero.rv --scenario zero.json --json`，场景 `[{"key":"Tab"},{"assertFocused":"Next"}]` 通过，换成 Toggle 报 No visible element labelled Toggle。前者证明实际焦点落点，后者只说明查找失败。保留失败基线，不把 Next 定为正确行为。

1. 关联 Ruvis docs/limitations.zh-CN.md 的 CSS-32。已确认顺序导航和键盘激活均依赖 ui/input.rs 中 eligible 的 bounds 检查。需区分零面积与隐藏、禁用、裁剪和卸载，保留指针命中边界。
2. Ruvue 的 apps/cli/src/ruvis_inspect.inc 中 assertFocused 经过 inspect_element，名称与角色查找及几何查询都要求绘制边界。计划分离焦点语义与绘制几何，保留同名歧义检查。不得伪造尺寸或修改第三方样式。
3. 联验两种真实执行路径，检查首次 Tab、Space 按下与释放、模型及选中语义、继续 Tab 到 Next 和反向返回，另测隐藏禁用与指针负例，最后回归原版 drawer.css。

补充原版 daisyUI modal.css 复现。CSS 分支 `tools/css-compat/relations.py --modal-focus` 直接操作零宽高、透明、固定定位的 .modal-toggle 复选框。Tab、Space、Space 后分别断言 Probe 宽度为 120、100、120 px，容差为零。CSS UI 报告 Chrome 可切换，注册表 Ruvis 0.2.2 两宿主第 4 步均期望 100、实际 120。去掉该参数，用另一个可聚焦复选框共享同一模型，原样式未覆盖，`:root:has(&)` 驱动的变量更新和宽度序列均正确。已核对脚本，未独立重跑。修复后须同时复测直接键盘路径和共享模型对照。

## CSS-28 抽屉打开后的固定定位（开放）

CSS UI 报告原版 daisyUI drawer.css 中模型驱动的 `.drawer-toggle:checked~.drawer-side` 在 Chrome 和两条原生执行路径均得到标记面积 0→6144→0。打开时 96×64 色块在 Chrome 的左上角为 (0,0)，原生为 (0,22)，相差 4224 个像素。主线基线仍报告不支持 position:fixed。该样本验证了选择器状态变化，定位仍失败，未覆盖 CSS-27 的键盘路径。

合入选择器分支时运行 `python tools/css-compat/filter.py <cli> --browser <chrome> --drawer`，核对两种宿主实际执行路径、三帧面积、左上角和逐像素差异。先以普通元素独立验证固定定位的包含块与滚动行为，再回归原版样本。保留原断言，不按样本偏移补偿。

## CSS-29 零圆角面板正扩张外阴影出现圆角（P1，开放）

CSS UI 报告 96×48 白底面板、零圆角、`box-shadow:0 0 0 4px #195db1` 在 Chrome 为方角，注册表 Ruvis 0.2.2 软件绘制四角圆化。104×56 对照区域中，两种宿主各三帧均相差 32 像素。无扩张的 `-4px 0` 对照六次均零差。

已核查 v0.2.2 的 ui/paint.rs 第 1931、1963 行。零模糊不走 RectShadow 路径，另一条路径从原始轮廓距离中扣除扩张量。Ruvis CSS-33 在 14f447e 以纯 Rust 软件绘制对照直角扩张矩形，确认此计算导致外角圆化。扩张 2、4、6 px 时整图分别差 12、32、56 像素，每角分别差 3、8、14 像素。水平偏移 −4 px、扩张 0 的对照零差。已核对 Ruvis 本地日志 `target/reviewtmp/shadow33/result.log`。Ruvue 集成时保留 style/motion/value.rs 向 box_shadows 传入 current 的改动，颜色解析与轮廓几何分开验收。

复测入口为 CSS 分支的 `python tools/css-compat/shadows.py <cli> --browser <chrome> --spread`。保留严格失败和无扩张对照，不增加圆角或像素补偿。

## CSS-30 行内原子盒与网格重叠（P1，开放）

关联 CSS-19 的行内格式化缺口。CSS UI 报告原版 daisyUI swap.css 在普通父容器下未映射 display:inline-grid。图案切换正确，网格子项未按预期重叠，四帧相对 Chrome 分别差 1024、1024、896、1024 像素。仅将父容器改为 flex 的对照中，两条原生路径四帧均与 Chrome 整图零差。该对照只用于定位，保留普通父容器的严格失败。

排入通用行内布局阶段。先用不含第三方样式的文本、行内网格和同格子项复现，分别验证外部原子盒的固有尺寸、换行、基线与行高，以及内部网格轨道、同格重叠与绘制顺序。核对 Ruvue 的 display 计算和下发，若缺少原生布局接口，再凭独立样例与 Ruvis 协调。与 inline-block 共用外部行内布局测试。

CSS 分支复测入口为 `python tools/css-compat/siblings.py <cli> --browser <chrome> --strict`，再追加 `--flex` 运行对照。分别留存两条执行路径、四帧像素差和元素几何，不能用 flex 对照代替普通父容器验收。

### CSS-30 补充：标签内独立控件与文本混排

独立 Rust 布尔模型下，`<label class="tab"><input type="checkbox" aria-label="Toggle" v-model="state"/>Toggle</label>` 无需第三方 CSS 即可复现。codex/m35-m40 在 826950c 上执行 check --fast，emit/live.rs 报 RV9001 Mixed inline content with independent controls。仅换成显式 span 的无样式对照也在该分支失败，诊断为 Mixed inline content requires text, span or br。

CSS UI 独立分支报告原版 daisyUI tab.css 配显式 span 时三帧与 Chrome 在两个宿主均 RGB 一致，直接文本版本仍在两条原生路径报 RV9001。两组测试的源码版本和样式条件不同。归入行内格式化阶段，优先核对匿名文本行盒、基线、换行和控件命中，保留标签关联、焦点、可访问名称和单次激活。合入时同步 RVUI v3 kind 30 的兄弟关系投影与宿主逻辑，用 tools/css-compat/tabs.py 默认场景和 --mixed 分别复测，不改原始标签。

## CSS-31 Menu 按钮内部差异（P2，开放）

CSS UI 独立分支报告已在 style/defaults.rs 按 layout_tag 统一普通盒的 overflow 和 box-sizing，修复语义标签默认裁剪。复核 Ruvue 本地 `target/css-postmerge-b6/target/css-menu` 已有 320×200 截图，initial、hover、press、release 四态中，required 与 off 整图 RGB 逐像素相同。相对 Chrome 每帧均有 902 个差异像素，全部位于按钮 [8,128) × [8,48) 内，含阴影的外部区域零差。此为原图复算，未重跑宿主。

保留原版 menu.css、App.rv 和 steps.json。下一轮按钮默认外观核查时，先用独立 120×40 border-box 按钮分别比较空内容、纯文字、默认边框与显式边框，核对计算样式、内容框及文字基线。边框和文字各自贡献尚未确定。集成后重放四态，单独报告内外差异，保留严格整图对照。

## CSS-32 普通容器显式焦点资格（P1，开放）

CSS UI 在原版 daisyUI collapse.css 中观察到 Chrome 首次 Tab 聚焦容器，再按 Tab 到 After。原样本位于 Ruvue 本地 target/css-postmerge-b6/target/css-collapse/App.rv。去除第三方 CSS 后，独立样例 `<template><window><div tabindex="0"><div>Expand</div></div><button>After</button></window></template>` 执行 `ruvue check App.rv --fast --json` 仍在 emit/live.rs 报 RV9001 tabindex requires a focusable control。改为 -1 也被拒绝。

核对 Ruvis v0.2.2 和本地候选 14f447e 的 ui/input.rs。Role::Group 被 interactive 排除。sequential 与 focus_preserving_modality 都依赖 eligible，set_tab_stop 只管理顺序排除。该需求适用于有尺寸的普通容器，与 CSS-27 的零面积交互控件分开。关联 Ruvis CSS-35。双方建议为 Group 显式启用独立聚焦资格，再用 set_tab_stop 区分 0 和 -1。该接口仍在设计阶段，当前候选未实现。

排入键盘导航阶段。待底层支持后，Ruvue 按能力接入 tabindex。0 允许顺序和程序聚焦，-1 仅允许程序聚焦，省略时保留默认行为。回归正反向 Tab、子控件与 :focus-within、动态属性、隐藏、卸载和模态作用域，检查无障碍角色以及 Enter 和 Space 不产生额外激活动作。保持旧版明确诊断，不伪造按钮或点击。

## CSS-33 自定义进度条填充（P1，横向确定值已验证）

原版 daisyUI 5.8.3 progress.css 在 Chrome、required、off 三条路径的前景像素均为 0、640、1280，整图 RGB 零差。`progress.py` 默认执行整图断言。[动态用例](../tools/css-compat/progress_parts.py) 覆盖 Rust 和脚本两种入口、两种宿主，验证限幅、状态切换和重要声明。恢复原生外观时只断言自定义绘制退出及对照控件，不要求系统外观与 Chrome 同像素。未定进度动画、强制颜色与尺寸过渡仍按独立能力判断。

以下为原始复现和接口核查记录。

CSS UI 报告原版 daisyUI 5.8.3 progress.css 在 appearance:none 下显示轨道，未显示填充。复算 Ruvue 本地 target/css-postmerge-b6/target/css-progress 的三张 320×200 原图。按 y=0、24、48 分取 160×8 区域，0%、50%、100% 的 #be2353 像素数在 Chrome 为 0、640、1280，在 required 和 off 均为 0、0、0。两张原生图 RGB 完全一致，轨道色均为 #f2d3dd。未重跑宿主。

Ruvis 0.2.2 的 ui/forms.rs 公开 set_progress 和 progress 数值接口。关联 Ruvis CSS-36。Ruvis 已确认 14f447e 在关闭原生外观后没有独立设置轨道和填充样式的接口，独立复算的三档像素数与上文一致。先用无第三方样式的进度条验证数值、语义和默认外观，再核查 Ruvue 对填充样式的解析与下发。覆盖动态更新、非 100 最大值、未定进度和外观切换。保留 CSS 分支 currentColor 混色及 :indeterminate 修复。复测入口为 tools/css-compat/progress.py --strict。

合入时另核查 style/motion.rs，保留外部关键帧不支持通道的局部诊断和有效轨道、内嵌严格诊断、媒体条件与 CSS-23 全局关键字处理。不得通过改写样本或叠加业务色块代替填充。

## CSS-05 补证：多层内阴影偏移（开放）

原版 daisyUI input.css 两个 320×40 输入框位置和宽度已与 Chrome 一致。复算 CSS UI 的 target/css-postmerge-b6/target/css-input-direction 下 400×180 截图，required、off 对 Chrome 各差 1348 个 RGB 像素。CSS UI 将上下边缘各 624 个像素定位到缺失的内阴影，其余 100 个像素待归因。本次只复算原图，未重跑宿主。

最小声明为 `box-shadow:0 1px rgba(0,0,0,.02) inset,0 -1px rgba(255,255,255,.1) inset`。Ruvis 的 ui/style.rs 中 set_inset_shadows 逐层只接受扩张量和颜色。先在 Ruvis 验证独立偏移、内裁剪和多层顺序，再接入 Ruvue 静态与动态样式并验证清除。此前保留诊断，使用 CSS 分支的 `tools/css-compat/input_direction.py --strict` 复验，不放宽整图要求。

## CSS-34 从 display:none 恢复时透明度未重写（CSS 分支已修，待集成）

原版 dropdown.css 菜单隐藏后 CssClocks 清空 previous，旧效果仍有 plan。当前分支 emit/runtime.inc 的 tracked 判断可能跳过 opacity 写入，使菜单恢复后仍透明。合并时保留 CSS 分支的连续性检查，仅同句柄且前后可见时延续过渡，重新显示时即使目标值未变也重写静态效果。保留同级来源位置判断复用的 RVUI kind 30。

复算 CSS 分支 tools/css-compat/dropdown.py 产出的 initial、hover、press、release、leave、keyboard 六态截图，required 和 off 对 Chrome 的菜单区域 [0,40,320,200) 共 12 次 RGB 零差。触发按钮仍有差异。未重跑宿主，合并后按原脚本复测并分别核对宿主身份。

## CSS-35 details 与 summary 的展开语义（P1，开放）

原版 daisyUI menu.css 使用 `:is(&,& :is(ul,menu)):has(>li>details[open])`。在 window 内分别放入 `<details open><summary>Title</summary><div/></details>` 和单独的 `<summary>Title</summary>`，本地调试 CLI 的 check 均在 1:19 报 Unavailable Ruvis primitive or component，分别指向 details 和 summary。复现无需样式表。CSS 分支用已有标签验证动态关系选择器，不能据此判定展开控件可用。

Ruvis v0.2.2 的 ui/contract.rs 声明 disclosure 1，ui/forms.rs 的 set_select_indicator 负责尾部箭头绘制。先由 Ruvue 核查展开状态、焦点和无障碍映射，缺少的底层能力再以独立样例提交。保留原标签。先测 open 缺省、存在及动态更新，首个 summary 的点击、Enter 和 Space 切换，折叠后内容的布局、焦点及无障碍树，展开后子项状态保留。再用原始 menu.css 对照 Chrome，验证切换时 [open] 与祖先 :has 同步更新及恢复，分别核验 rust-view 与 static-rust。

## CSS-10 补证：不对称圆角与普通文字背景

- P1 不对称圆角。CSS 分支普通 Visual::Text 的实线边框已复用 Decoration.radii。复算 target/css-text-corners 与 target/css-bound-corners 两组截图，required 和 off 六帧逐帧 RGB 相同。120×48 文字与面板各一，边框 4px，按左上起顺时针指定半径。相对 Chrome，16 0 16 16 的整帧差 276 像素，仅右上 16 时差 92，四角均 16 时零差，两组恢复帧均差 276。CSS UI 已验证文字与面板左右角区域相同，先用独立面板核查不对称角绘制，暂未归因。复测 CSS 分支 `tools/css-compat/text_corners.py --strict` 及追加 `--bound` 的路径，保留原断言。本次未重跑宿主。
- P1 无边框文字背景。Ruvis v0.2.2 的 ui/style.rs 中 Decoration 仅含 radii、border 和 shadow，尚未确认普通 Visual::Text 可独立填充纯色背景。保留诊断，单独验证无边框文字的背景、圆角裁剪、动态换色与清除，核查原生接口后再接入，禁止用边框或阴影补偿。

合并时保留 CSS 分支 runtime.inc 的 Extras::Text、development_style.inc、live.rs 与 style.rs 的半径传递，沿用现有 RVUI 格式。
## CSS S0～S3 联验（独立分支，基线 b6dbcfc）

- S0 单独移植主线 CSS-23，保留主题媒体条件、外部错误恢复和有效动画轨道。wide.py 在 0、500、1000 ms 对两种 Rust 宿主的六帧进行 Chrome RGB 对照。三行左沿依次为 [0,0,0]、[50,40,60]、[100,80,120]。原始导入警告由 3002 降至 2978。
- S1 注册数字、百分比、角度，按依赖顺序验证计算类型。显式作用域根、终止边界、嵌套父引用及接近度已接入。computed.py 对照三态，注册变量控制的尺寸为 150×32 → 90×44 → 150×32。作用域内按钮宽 96，终止边界内为 64 → 80 → 64。此阶段导入警告 2970 条。选择框 :open 另用 open_state.py 验证。
- S2 disclosure.py 对照两个独立折叠区，Rust 和无脚本模板各跑开发与编译宿主。折叠时标题 120×32，展开后 160×40，核对展开语义、焦点和 Tab 顺序。constraints.py 比较五步共 30 个边界，含单个邮箱格式、复选框、只读和禁用、独立 ARIA、祖先关系。此阶段 101 例通过，61 例有警告，共 2724 条。浏览器的 :user-valid 和 :user-invalid 仍保留诊断。
- S3 layers.py 分别比较圆锥背景、椭圆径向背景、子树径向遮罩。两种 Rust 宿主整帧一致。初始和恢复时，各区相对 Chrome 有 4549、1105、8 个像素不同，MAE 约 0.1646、0.1199、0.0007，单通道峰值均为 1。移除图层时三块区域逐像素一致。--strict 仍报告量化差异。保留上游 CSS-39 的非正方形极角、重复渐变、硬色标及 GPU 缺口。未将此结果外推为 daisyUI 的完整渐变动画还原。

协议变更仅在使用新功能时出现。折叠计划新增 Expr 11 和 Target 3，约束关系使用状态列第 21～29 位，保留第 20 位。Effects 的渐变标记 0/1 保持原编码，2 为图层扩展。旧客户端需重建后才能读取新功能。

## CSS 封版复核台账

- 已修复。间距、边框与圆角简写在长属性 revert 或 revert-layer 后错误保留旧值。使用计算方向和分量级回滚。回归见后端 rollback_applies_to_each_spacing_longhand 及 tools/css-compat/rollback.py。
- 已修复已审类型。变量替换为不合语法的尺寸及间距时不再恢复先前声明。仍不把无法计算的合法单位归为非法值。
- 已修复。负 tabindex 触发器保留弹层的顺序锚点，跳过锚点本身。回归见 popover_stack.py --negative。
- 已修复。视图更新独立重映射布局父节点与逻辑父节点，避免未换父编辑器重建。回归见 tools/check-watch-transaction.py。
- P2 待测。弹层打开时 commit_popovers 在同步中重建顺序表与轻触关闭归属。大树深层级的耗时尚未量化。需对比静止、密集局部更新及多层弹层，分别记录遍历节点数与帧耗时。目前未发现静止轮询。
