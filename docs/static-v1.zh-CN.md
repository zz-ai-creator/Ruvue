# 静态编译契约 1.0

> 本文记录早期版本的行为。脚本执行、回调与引擎选择以 [M7](m7.zh-CN.md) 为准。

[English](static-v1.md) · 简体中文

工作区编译器于 2026-12-17 冻结静态子集，基于 Slint 1.19.1、edition 1.19。[能力矩阵](specification/slint-capabilities.zh-CN.md)列出候选范围，冻结承诺仅覆盖下表验证的具体映射。

## F1 · 范围与证据

80 项验证通过，5 项延期，12 项保留在原生层，2 项交由宿主。表中序号对应 [53 组用例](../crates/ruvue-backend-slint/tests/static-v1.json)的文件顺序。部分用例同时覆盖多项映射。[回归测试](../crates/ruvue-backend-slint/tests/freeze.rs)核对生成片段和 Slint 语义检查结果，单次替换后验证错误信息及源码行列。共用反例验证的是组合场景。S010 另查弃用警告。

| 编号 | 能力 | 用例与预期片段或处置依据 |
|---|---|---|
| S001 | UTF-8 源文件 | 1 · `東京` |
| S002 | 标识符与词法 | 2 · `root.rv-alpha` |
| S003 | component、inherits | 3 · `@children` |
| S004 | 元素 ID、self、parent、root | 4 · `rv-child-snapshot.rv-result` |
| S005 | import 与别名 | 3 · `@children` |
| S006 | export、重导出 | 5 · `Panel as RuvueLib` |
| S007 | @children | 3 · `@children` |
| S008 | 命名插槽与转发 | 延期，等待 Slint 实验语法稳定 |
| S009 | interface、implement | 延期，等待 Slint 实验语法稳定 |
| S010 | 弃用标记 | 6 · `parent.width` |
| S011 | 原生 Slint 入口 | 5 · `Panel as RuvueLib` |
| S012 | in property | 7 · `rv-heading: "Profile"` |
| S013 | out property | 4 · `rv-child-snapshot.rv-result` |
| S014 | in-out property | 8 · `rv-enabled <=> root.rv-autosave` |
| S015 | private property | 9 · `root.rv-username =` |
| S016 | 单向表达式绑定 | 10 · `root.rv-active ?` |
| S017 | 命令式赋值 | 9 · `root.rv-username =` |
| S018 | 双向链接 `<=>` | 8 · `rv-enabled <=> root.rv-autosave` |
| S019 | 结构体字段链接 | 延期，行标识和写入权限尚未定义 |
| S020 | changed 回调 | 11 · `changed rv-running` |
| S021 | init | 12 · `init =>` |
| S022 | global、导出全局对象 | 13 · `Palette.background` |
| S023 | 静态属性类型 | 10 · `root.rv-active ?` |
| S024 | int、float | 14 · `<int> rv-n: 16777217` |
| S025 | bool | 10 · `root.rv-active ?` |
| S026 | length、physical-length、rem | 15 · `root.rv-size * 1px` |
| S027 | percent | 16 · `parent.width` |
| S028 | duration、angle | 17 · `interval: 1s` |
| S029 | string 与插值 | 18 · `"" + root.rv-n` |
| S030 | color、brush | 19 · `@linear-gradient` |
| S031 | 渐变与颜色运算 | 19 · `@linear-gradient` |
| S032 | image、@image-url | 20 · `@image-url` |
| S033 | struct、enum | 21 · `density: compact` |
| S034 | 内建结构体 | 延期，缺少稳定的所有权与字段类型映射 |
| S035 | 内建枚举 | 21 · `density: compact` |
| S036 | 数组与 Model | 22 · `rv-loop-user.name` |
| S037 | easing、键值、特殊数据类型 | 保留 Slint 原生表示以保持类型语义 |
| S038 | 显式和隐式转换 | 14 · `<int> rv-n: 16777217` |
| S039 | 字段、索引、条件表达式 | 22 · `rv-loop-user.name` |
| S040 | 算术、比较、逻辑运算 | 23 · `root.rv-username !=` |
| S041 | 语句块、局部变量、条件及赋值 | 24 · `let rv-local-value` |
| S042 | 函数与可见性 | 25 · `Math.max` |
| S043 | pure、惰性求值 | 23 · `root.rv-username !=` |
| S044 | callback、连接与参数 | 26 · `rv-event-submitted` |
| S045 | 带返回值的回调 | 27 · `validate(rv-arg)` |
| S046 | 回调别名 | 26 · `rv-event-submitted` |
| S047 | Math | 25 · `Math.max` |
| S048 | Platform | 原生平台或窗口服务依赖后端 |
| S049 | FontWeight | 28 · `font-weight: 700` |
| S050 | @tr、资源及全局函数 | 29 · `@tr(` |
| S051 | 原生表达能力之外的逻辑 | 由宿主选择可选脚本引擎 |
| S052 | if 条件元素 | 30 · `if root.rv-active` |
| S053 | for、行数据与索引 | 22 · `rv-loop-user.name` |
| S054 | match 元素 | 延期，等待 Slint 实验语法稳定 |
| S055 | states 与 when | 31 · `Palette.foreground` |
| S056 | 状态覆盖 | 31 · `Palette.foreground` |
| S057 | animate | 32 · `animate opacity` |
| S058 | transitions 的 in / out | 32 · `animate opacity` |
| S059 | x、y、width、height、z | 33 · `min-width: 448px` |
| S060 | min、max、preferred 尺寸 | 33 · `min-width: 448px` |
| S061 | HorizontalLayout | 34 · `padding-left: 32px` |
| S062 | VerticalLayout | 34 · `padding-left: 32px` |
| S063 | spacing、padding | 34 · `padding-left: 32px` |
| S064 | horizontal-stretch、vertical-stretch | 35 · `horizontal-stretch: 2` |
| S065 | FlexboxLayout | 36 · `FlexboxLayout` |
| S066 | alignment、cross-axis-alignment | 36 · `FlexboxLayout` |
| S067 | cross-axis-line-alignment、spacing-horizontal/vertical | 36 · `FlexboxLayout` |
| S068 | layout-order、cross-axis-self-alignment | 37 · `layout-order: 2` |
| S069 | GridLayout、Row | 38 · `rowspan: 2` |
| S070 | 默认尺寸与定位 | 39 · `width: parent.width` |
| S071 | visible、opacity、clip | 40 · `visible: root.rv-shown` |
| S072 | 变换、坐标换算 | 41 · `transform-rotation` |
| S073 | Rectangle 边框、背景、圆角 | 39 · `width: parent.width` |
| S074 | 阴影等视觉效果 | 42 · `drop-shadow-blur` |
| S075 | Text | 43 · `wrap: char-wrap` |
| S076 | StyledText | 保留 Slint 原生表示以保持类型语义 |
| S077 | Image | 20 · `@image-url` |
| S078 | Path | 保留 Slint 原生表示以保持类型语义 |
| S079 | accessibility 属性 | 44 · `accessible-label: "Search"` |
| S080 | TouchArea | 45 · `clicked =>` |
| S081 | Flickable | 46 · `content-height: 120px` |
| S082 | SwipeGestureHandler | 原生输入和手势分发依赖后端 |
| S083 | ScaleRotateGestureHandler | 原生输入和手势分发依赖后端 |
| S084 | DragArea | 原生输入和手势分发依赖后端 |
| S085 | DropArea | 原生输入和手势分发依赖后端 |
| S086 | 按键与焦点导航 | 47 · `rv-child-editor.focus()` |
| S087 | FocusScope、焦点转发 | 47 · `rv-child-editor.focus()` |
| S088 | TextInput | 48 · `text <=> root.rv-title` |
| S089 | TextInputInterface | 原生输入和手势分发依赖后端 |
| S090 | Window | 49 · `export component App inherits Window` |
| S091 | Dialog | 50 · `kind: cancel` |
| S092 | PopupWindow | 51 · `rv-child-info.show()` |
| S093 | ContextMenuArea 与菜单 | 52 · `activated =>` |
| S094 | Tooltip | 原生平台或窗口服务依赖后端 |
| S095 | WindowMoveArea | 原生平台或窗口服务依赖后端 |
| S096 | SystemTrayIcon | 原生平台或窗口服务依赖后端 |
| S097 | Timer | 17 · `interval: 1s` |
| S098 | 标准控件与样式 | 53 · `value <=> root.rv-level` |
| S099 | 宿主回调与原生视图 | 宿主管理原生视图和回调生命周期 |

## F2 · 编译规则

脚本使用 `.value`，模板自动解包，`ref(0)` 推断为整数。模型行只读。渐变、事件转发、对称过渡和焦点操作仅覆盖已测形式。定时使用 Slint Timer。排除任意 JS、隐式生命周期与定时辅助函数。

应用窗口使用 `Window`。`div` 映射至原生布局。按钮与触摸区域点击映射至 `clicked`。Text 自行决定高度。默认模型分别使用 TextInput、LineEdit 的 text，Slider、SpinBox 的 value，Switch、CheckBox 的 checked，以及本地组件的 modelValue。

## F5 · 交互与平台限制

[原生回归](workspace.zh-CN.md)通过测试后端验证[设置、绑定与事件](../crates/ruvue-backend-slint/tests/native-p1/acceptance.rs)，覆盖重置、文本、条件显示、双向更新和键盘提交次数。[模型对照](../crates/ruvue-backend-slint/tests/native-p1/probe.rs)覆盖插入、替换、重排、删除和行更新。

系统实机验收延期。模拟后端无法验证真实输入法候选窗、读屏输出、系统模态、原生翻译目录切换、GPU、麦克风采集和其他操作系统行为。

## F6 · 兼容性

`ruvue capabilities --json` 提供 `staticContract`、`frozen` 和覆盖统计。继续修复缺陷、改善诊断、工具及性能。新增语义须经过版本评审和兼容性测试。
