# CSS 属性审计与软件图层边界

本文记录特定版本的测量。当前声明和限制见[生成参考](reference/css.zh-CN.md)和[样式范围](css-scope.zh-CN.md)。

基于 Ruvue b2a7fac 和注册表 Ruvis 0.2.3。原始 MDN 清单的 89 条已有样例、88 条源码线索和 319 条待核查记录采用不同证据口径。复测使用[同一组 496 个标签与取值](../tools/css-compat/properties.csv)，每个标签先验证不带声明的空白对照。

| CLI context 结果 | 基线 | 本轮 |
|---|---:|---:|
| 具体值无诊断通过 | 173 | 218 |
| 具体值拒绝 | 308 | 263 |
| 仅测试全局复位关键字且被拒绝 | 15 | 15 |

每行只测一个值和一个标签。举例来说，`d` 在 div 上通过检查不证明画出了 SVG 路径，单测 `offset-distance` 被拒也不能推断完整路径动画不可用。依赖显示模式的 Flex 样本带有 `display:flex`。按样例单独记录警告和错误码。仅针对下面列出的路径验证行为。

## 已接入

- **物理和逻辑边框**。支持四边简写、分边 style、block / inline 和两个轴的 start / end 简写及 width、style、color。横排下按计算后的 direction 映射，支持双值、实体色、currentColor、solid、none、hidden 和非负像素宽度。短写允许顺序变化，省略宽度取 medium。dashed、dotted、double 等保留诊断。后端先合并各边级联，再决定实际宽度和颜色。相邻边不同颜色的斜接及圆角仍可能有差异。
- **文本和布局**。`text-wrap` 与 `text-wrap-mode` 的 wrap / nowrap 复用 TextStyle.wrap。未实现 balance、pretty 或指定词内断行策略。`overflow-inline`、`overflow-block` 在横排下沿用物理 x、y 轴的裁剪及滚动。单元测试检查换行字段和布局轴。wrapping.py 检查背景盒高度 40→20→40 和裁剪区域 48×48→80×80→48×48。
- **软件合成**。div 布局路径通过 Scene::set_layer_style 处理最多 16 个顺序滤镜。blur 支持 0 至 128 逻辑像素。brightness、contrast、invert、opacity、saturate、grayscale、hue-rotate 和 sepia 使用颜色矩阵。drop-shadow 使用子树的透明度轮廓，支持两轴有符号偏移（各不超过 4096px）、可选的 0 至 64px 标准差和前置或后置颜色，省略颜色时使用 currentColor。传入 Ruvis 的模糊宽度为标准差的两倍。拒绝 inset、扩张半径和逗号分隔的阴影列表，可按顺序串联多个滤镜。backdrop-filter 只接收单个 blur。mix-blend-mode 映射 normal、multiply、screen、overlay、darken、lighten、color-dodge、color-burn、hard-light、soft-light、difference、exclusion、hue、saturation、color、luminosity。none 或 normal 清除对应效果。非法组合整条拒绝，显式 GPU 不支持该图层时返回错误。RVUI Effects 的梯度选项扩展 tag 3，旧 0、1、2 编码保留。

## 验收

运行 [CSS 回归说明](../tools/css-compat/README.md) 中的 verify.py，或单独运行 properties.py、edges.py、composite.py 和 blur.py。后面三项使用同一浏览器、两个 Rust 宿主以及初始、切换、复位三个状态。

- 边框固定样例验证逐边绘制、方向反转、颜色覆盖、隐藏与恢复。合成样例验证反色、multiply 和子树亮度。各自 18 个 96×96 区域与 Chrome 严格 RGB 比较。
- 模糊使用 4px 黑白分界。Ruvis 普通滤镜和背景滤镜在交界处均为 117、138，Chrome 为 115、140。初始及恢复时每个宿主两块区域分别相差 3422 和 1932 个像素，MAE 分别为 5.5085、1.2146。软件层以边界裁剪，普通模糊无法在边界外扩散。移除时和无滤镜对照区零差。模糊行为测试保留全部偏差，不能记作逐像素一致。
- CLI 严格模式对外部 CSS 的实线边框放行。虚线在同一字节位置保留 RV9102，语法恢复用例独立执行。

## 尚未接入的候选项

以下是现有公开接口与通用 CSS 语义之间的差距。部分可由 Ruvue 后续实现，不能一概归因于渲染器。

| 范围 | 证据和限制 |
|---|---|
| visibility、pointer-events（注册表 0.2.3，候选版已接入 [pointer-events](css-scope.zh-CN.md#指针命中)） | ui/input.rs 的 set_pointer_click 只启用已注册 Group 的主键点击。透明度、禁用和隐藏无障碍节点各自无法提供保留布局、子节点覆盖与命中穿透的组合。 |
| order | Taffy Style 没有 CSS order 字段。仅修改 z-index 不能改变布局。需要在宿主独立维护布局顺序，同时保留源顺序、焦点和选择器语义。 |
| text-indent、vertical-align | 首行缩进和基线仍需独立验证。word-spacing、overflow-wrap、word-break 和 line-break 已接入 paragraph-style，范围见 [CSS 支持说明](css-scope.zh-CN.md)。 |
| text-shadow、text-decoration-color/style、text-underline-offset、caret-color、accent-color | ui/runs.rs 的 TextRun 使用布尔下划线。盒阴影不是字形阴影，编辑器前景色不是插入符颜色，按钮主题无法覆盖所有强调色控件。 |
| background-size/position/repeat、background-clip/origin、background-blend-mode | ui/layers.rs 的 Field 以边框盒归一化，LayerStyle.blend 合成整个组。图像控件的 fit 和 position 不会建立 CSS 背景定位区、分层裁剪或平铺。 |
| scroll-behavior、scrollbar-color、touch-action、scroll-snap-type | ui/scroll.rs 的轴、滚动链、位置与可见性缺少独立配色、平滑时序、手势仲裁和吸附目标。 |
| list-style-type | 当前 li 具有列表项语义，仍需标记盒、计数和缩进。不能通过修改标签文本冒充标记。 |
| clip-path、isolation、perspective、transform-style、content-visibility | 图层的透明度遮罩不能替代路径命中和裁剪。现有二维变换不能表示三维投影。隔离组、跳过内容但保留盒几何需要独立契约。 |

所有未实现的取值继续按原有严格检查或外部样式诊断处理。维护时同时更新 CLI 能力、双语文档探针与独立行为测试。

<details>
<summary>历史对照与逐项实现记录（含当时未解决的差异）</summary>

## 六库与主线对照

同一份 CLI 运行 32 组回归，另验 496 项属性快照和双宿主换行裁剪。六库 101 份 check/emit 和 11 份输出检查通过，警告 2724 条，仍有 56 组根因。Chrome 69 帧原生输出与基线逐像素一致。Gallery 12 帧和 6 个稳定态均达标，18 张原生截图中 15 张未变。

该批次的 Pure 按钮组在初始、聚焦和稳定帧均有局部差异。后续[六库对照](compatibility/libraries.zh-CN.md)中按钮已横排。原始规则给非末项设置 1px 半透明右边框。新绘制的分隔线位于已有布局的右边缘。初始帧在 y=420 时，Chrome 在 x=287 和 362 附近出现内部分隔，原生在 x=307 处出现分隔。初始帧与原生基线有 588 个像素变化。局部 MAE 从 5.380 升至 5.412，初始整帧从 1.281 升至 1.288，聚焦与稳定态从 1.283 升至 1.290。这些数值仅用于追溯当时的边框变化。

## 增量行为验证

- `grid-template` 支持显式行列轨道，保留隐式设置。`grid` 同时重置隐式轨道，支持一侧 auto-flow 与 dense。命名区域字符串简写不在本次范围内。
- `atomic.py` 原样比较行内独立盒、Grid 和语言继承。后两区双宿主与 Chrome 一致。首区空行内盒换行缺少父字体基线下方的空间，初始和恢复各 320 个像素、切换后 640 个像素不同。保留严格断言，跟踪 Ruvis CSS-42。
- `editable.py` 对两个脚本宿主切换 readonly 和 disabled，检查编辑器、按钮的 :read-write、:read-only 与 [readonly]。不涵盖 contenteditable。
- `hue.py` 检查软件颜色矩阵，含角度、负转数、百分度与清除后恢复。硬件渲染能力未扩展。
- 宽度媒体条件支持正反向比较、等号及同向链式区间。严格边界用宿主逻辑宽度相邻浮点值表示，媒体条件中的 em 与 rem 仍按初始字号计算。

### 弹层与过滤序号

`overlay_state.py` 与 `overlay_relations.py` 验证已有 dialog 的 :modal、:popover-open、相邻触发器及父节点的 :has()。支持单段子代或后代查询中 :nth-child 和 :nth-last-child 的 of 列表，筛选计数和目标条件独立，沿用十个动态关系谓词上限。复杂路径与多重序号仍会诊断。普通元素的 popovertarget 默认动作另由独立弹层用例验证。

六库 101 例通过，有警告的仍为 61 例。按每条原始诊断计数，首轮 2638 条，加入相邻弹层匹配后 2566 条，加入关系中的过滤序号后 2206 条，分为 54 个排查组。Tailwind 主样本 28 条不变，daisyUI 主样本从 961 降到 745。以上不表示完整组件还原率。

独立严格对照 `rank_filter.py` 在 Chrome 159.0.8154.108 的 changed 帧失败。勾选后等待 250ms，三个选择器的 querySelectorAll 数量从 1/0/0 变成 0/1/1，getComputedStyle 与截图仍显示原色。重新解析同一份样式后颜色更新，两宿主直接显示更新后的灰、绿、蓝。保留三块各 9216 个差异像素的原始比较，未在测试中强制样式刷新。

### 视口方向

orientation 以 Scene 当前逻辑尺寸判断，宽大于高为 landscape，其余为 portrait。与宽度、主题和减少动画偏好独立组合，规则与关键帧使用相同条件。RVUI 原有媒体字节的低位仍表示减少动画，第二位表示需要方向变体。没有方向查询时原编码保持不变。旧宿主不能读取启用方向查询的新文档。

`orientation.py` 比较 240×320、240×240、320×240、321×240 的整张 Chrome 截图，开发和静态 Rust 宿主八次对照 RGB 均一致。原生侧逐尺寸独立启动，未验证同一原生窗口连续缩放。forced-colors 和主要输入设备信息尚缺可靠的宿主来源，仍保留诊断。

### 固有尺寸

- width、flex-basis 和 flex 的基准值复用 Taffy Dimension。支持 min-content、max-content、fit-content、stretch 和带像素或百分比上限的 fit-content()。Chrome 159 不接受普通宽度上的函数形式，此项只按 Taffy 能力记录。
- Flex 和 Grid 子项的 height 复用同一组值。普通块高度仅额外接入 stretch。min-width、max-width 和相应高度限制中的固有值仍保留诊断。
- 显式和隐式 Grid 轨道支持 min-content、max-content、minmax() 的固有边界和单独的 fit-content() 轨道。
- `intrinsic.py` 按原始 RGB 比较宽度、Flex 基准与高度、Grid 轨道在切换和恢复时的渲染。`intrinsic_text.py` 在同一字体引擎里比较 fit-content 与自然宽度，并检查 stretch 和外边距。两宿主本次文字宽度分别为 62、62、240 像素，测试不依赖固定字宽。

### 文本盒背景

软件宿主支持矩形、两轴裁剪的独立文本盒纯色背景、透明色和绑定的 background。保留前景文字、!important 优先级与逻辑节点。最后一个背景清空时同时移除空软件组，避免改变字形抗锯齿。段内单个富文本片段、圆角和可见溢出仍保留诊断。

Ruvis CSS-43 跟踪软件背景在可见溢出时超出盒边界。未加裁剪的 `text_bound.py` 和 `text_background.py` 保留原始探针，当前不安全组合会拒绝。独立的 `--clipped` 变体检查显式裁剪的路径，前者验证绑定、前景字形和重置，后者逐区域比较 Chrome。未更改宿主溢出策略。

## 普通元素弹层

在独立布局盒上使用字面量 `popover="manual"`，用 `<button type="button" popovertarget="box">` 指向同一视图的 `id="box"`。可用 `popovertargetaction="show"` 或 `"hide"`，省略时切换。支持 div、独立 text、button 及映射到相应盒的语义标签。保留原元素与逻辑父链，关闭时隐藏，打开时在视口层布局。`:popover-open` 和父级 `:has()` 跟随状态更新。显式 autofocus 可转移焦点。手动模式下 Escape 和外部点击均不关闭。

`tools/css-compat/popover.py` 用 section 验证裁剪祖先、键盘与指针操作、重复显示和隐藏、焦点及弹层底色的像素边界。通过 `--rust` 和 `--autofocus` 分别覆盖 Rust 状态与自动聚焦。用例明确指定尺寸、边框、内边距和背景，未验证浏览器默认外观或所有顶层叠放组合。标准输入宿主已接入 beforetoggle 和 toggle，支持 auto 与 hint 的轻触关闭。关闭前主动清焦依赖 element-blur。RVUI 使用 Bindings 第 4 位（16），与 dialog 绑定独立。

## ID 选择器

`#id` 按大小写精确匹配静态 id，支持字母、数字、下划线及连字符，遵循 CSS 标识符起始规则。级联分别累加 ID、类和标签，`:is()` 取最强分支，`:where()` 不计优先级。`[id=…]` 保持属性选择器的权重。含特殊分隔符的转义标识符仍受限。

## OpenType 字形变体

普通 Scene 文字的 `font-variant` 简写按连字、大小写、数字、东亚字形和历史字形分组，省略组复位，冲突值整条拒绝。`none` 关闭连字，`normal` 清除变体。字距调整、显式 `font-feature-settings` 和变化轴不随简写清除。沿用 Ruvis 排字功能，需要字体提供对应字形，不合成缺失的小型大写或历史字形。编辑器、行内 span、emoji 变体及自定义特性值函数不在本次范围。

`font_variant.py` 在同一帧比较继承简写、直接 pnum 标签、全局复位和数字长属性复位。若字体不提供可区分的比例数字，负对照会失败。用例验证宿主排字，未断言跨平台字形一致。

## 字体简写

`font` 支持 normal、italic、small-caps、bold 和整数权重，后接受支持的正长度或百分比字号、可选斜杠行高及字体族列表。字号的 em 和百分比取父级字号，行高的 em 和百分比取元素最终字号。简写清除省略的字体特性与变化轴，保留字母间距。`@supports` 共用取值语法。系统字体关键字、拉伸、相对权重和特殊字号关键字仍受限。

`font_shorthand.py` 在 Chrome 和两个 Rust 宿主各自比较简写、等价长属性和不同字重字形的负对照。逐像素断言只用于同一个宿主内的等价写法。

## 高度与宽高比媒体查询

`width`、`height`、`aspect-ratio`、`resolution` 共用等值、min/max、开闭区间和双向链式比较逻辑。高度使用视口逻辑像素，媒体 em 和 rem 以初始 16px 为基准。宽高比使用逻辑宽度除以逻辑高度，可写正分母分数或单个非负数。比较沿用宿主 f32 精度，排他边界取相邻浮点数。未支持负值及零分母。方向、主题、减少动态效果与这些范围可以组合，关键帧定义和普通声明都按当前区间筛选。

每轴最多 32 个断点，三个尺寸轴的区间和等值点组合最多 512 组，超限明确报错。方向、主题和减少动态效果另外计数。RVUI 媒体标志 bit 2 表示附加高度、宽高比表，未使用时不写附加表。共享和编译宿主均从 Scene 逻辑尺寸选择样式。使用新增查询的应用需要重新生成宿主与视图。

分辨率接受非负的 dpi、dpcm、dppx 和 x，96dpi 等于 1dppx。提供 raw-input 1 的 Ruvis 候选宿主通过 `Scene::scale_factor()` 读取当前 f32 比例，尺寸相同但比例变化也会触发样式重算。注册表 0.2.3 宿主用断点处物理宽高除以目标比例，和 Scene 的实际逻辑宽高比较。若两个比例在两轴的 f32 逻辑尺寸上均不可区分，则按相等处理。即使逻辑尺寸未变，物理尺寸变化也会重算分辨率条件。RVUI 的 media_flags 第 4 位控制独立的可选分辨率断点表，原有高度、宽高比表保持不变。

`tools/css-compat/resolution.py` 在同一逻辑窗口内按 1、1.25、1.5、2、1.25、1 倍缩放，逐帧对照 Chrome 和两个脚本宿主的整图 RGB。设置 `--ruvis-path` 指向 raw-input 1 候选时，还单独验证相邻 f32 比例在物理尺寸和逻辑尺寸均相同时能来回切换断点。相邻值按传入的比例验证。此测试使用场景调整尺寸接口，未验证跨物理显示器拖动。

`tools/css-compat/viewport_axes.py` 对照 Chrome 与两个 Rust 宿主，覆盖 320×239、320×240、320×241 和 240×240 四种初始视口。另用场景动作 `{"setViewport":{"width":320,"height":240,"scale":2}}` 在同一窗口连续调整 6 次，对照 Chrome 对应设备比例的截图。三个参数均必填，宽高为逻辑像素，按 scale 乘积取整为物理尺寸，零尺寸、非法比例和超出 Scene 表面上限均报错。关键帧单测另外验证切换范围后可重新选中原定义。

## 入场过渡

支持顶层和规则内嵌的 `@starting-style`。正常显示时不应用入场规则。首次挂载或元素自身或祖先的 display 从 none 恢复时，使用普通规则和入场规则一起级联得到起点，保留顺序、选择器优先级、层、媒体条件、变量和 !important。只启动终态 transition 列出的有效通道。没有过渡的属性直接呈现终态。

- 未提供 motion-tracks 1 的旧宿主支持无延迟的 opacity，以及不和 transform 列表混合的独立 scale、rotate、绝对长度 translate。合成到同一仿射矩阵的多个通道需要相同时间和缓动。
- 默认注册表 Ruvis 0.2.3 和其他 motion-tracks 1 宿主使用独立轨道，还支持带延迟的通道、相对 translate 和 transform。当前入场规则内仅接受上述五种属性。未覆盖离散 display 过渡及完整浏览器顶层行为。
- RVUI 在有起点的运动计划前写入旧读取器无法接受的计数标志，无起点时沿用原布局。使用入场样式时需要一起重建宿主和视图。

`tools/css-compat/starting_style.py` 将 Chrome 动画暂停在 0、500、1000 毫秒，在首次挂载和重新显示时与两个脚本宿主的 240×60 区域做严格 RGB 比较。第二轮在 500 毫秒隐藏，再次显示时从头验证。默认切换元素自身，`--ancestor` 切换祖先，后代保留计算后的 display。包括中途数据更新、后置覆盖和无过渡对照。`--scale` 联合验证透明度和缩放，`--translate` 叠加延迟 250 毫秒的百分比位移，`--ruvis-path` 可选择候选渲染库。浏览器在创建动画的同一任务中暂停，避免重新显示后在暂停前已经播放。

六库原始样本在 1c5cceb 的检查和生成通过 101/101，59 个样本仍有警告。与 17c9678 相比，警告从 2189 条降至 2129 条，归类从 53 组降至 52 组。解析入场规则后，内部的 `&:target` 仍会报告未支持的伪类。以上数量不衡量视觉一致性。

### details 内容可见性

首个元素须为唯一的 summary。其余直接子元素可以分别使用静态 hidden、绑定 :hidden 或 v-show。折叠会额外隐藏内容，展开时保留每个子元素当前的显示条件。同一个元素仍不能同时使用 hidden 和 v-show。匹配 `::details-content` 时可为 summary 之后的内容生成独立布局盒。选择器按原模板匹配后才将内容挂入该盒，收起时直接隐藏。子项从内容盒继承字号、颜色和自定义属性。选择器仍从原始 details 元素继续匹配。暂不支持离散折叠过渡和动态切换 display:contents。当选择器要求的祖先类在模板中完全不存在时，跳过候选盒。类出现在其他分支或动态状态未命中时仍可能存在无样式的盒。

`tools/css-compat/disclosure.py` 对照 Chrome 的展开状态、键盘操作、焦点和静态隐藏，并在两个脚本宿主验证折叠期间更新绑定以及重新展开。

`tools/css-compat/details_content.py` 对照 Chrome 和两个脚本宿主，验证仅在 [open] 下声明的内容盒、内边距、Flex 间距及直接子项、相邻兄弟与位置选择器。每次展开都严格核对两个按钮的坐标和尺寸。`--owner-state` 另行验证内容盒样式固定时子节点能按 details 原始状态匹配 [open]。 `--inherit` 在两次展开时验证 20px 字号下的 5em 和自定义属性尺寸，并将 currentColor 背景的 80×20 像素区域逐像素对照 Chrome。

六库原始样本在 6ce7cc2 上通过 101/101 检查与生成。相较 1c5cceb，警告从 2129 条降至 2033 条，仍有 59 个样本和 52 组警告。其中 disclosure-parts 从 135 条降为 39 条，daisyUI 主样本从 66 条降至 18 条。该统计仅表示诊断变化。

### 固定的 display:contents

普通非根容器可在所有样式变体中固定使用 `display:contents`，包括多层嵌套。容器保留原标签、逻辑父子关系及继承，原生布局将子项直接挂到最近生成盒的祖先。容器自身的间距、尺寸和背景不生成盒。支持 `@supports (display:contents)` 查询。RVUI 使用 media_flags 的第 3 位标示需要展平的文档，使用此功能需同时重建宿主。

`tools/css-compat/contents.py` 及其 `--grid` 模式对照 Chrome 与双脚本宿主，检查 Flex 和 Grid 下的子项位置、尺寸、兄弟和序号选择器、变量继承以及 v-show 收起和恢复。媒体条件等导致 contents 与实体盒动态切换时报告诊断。暂未覆盖替换控件、完整行内排版和辅助技术的展平语义。

脚本和 Rust 宿主在完整投影下使用同父节点重排。列表反转时保留具有稳定键的节点及焦点。存在弹层、身份变化或局部投影时仍走原有回退路径，不保证保留焦点。`tools/css-compat/contents_order.py` 对照 Chrome，检查 Enter 触发反转后按钮的位置、序号样式、焦点和后续 Tab 顺序。`--rust` 检查两种 Rust 宿主，`--boxed` 检查普通 Flex 容器。隐藏和恢复后的反向 Tab 顺序由 `contents.py` 验证。

固定展平在 ae5b1ce 上的六库复测通过 101/101，59 个样本仍有警告，共 2033 条、52 组。

`tools/css-compat/drop_shadow.py` 和 `drop_shadow_blur.py` 比较透明父盒中的子项轮廓、正负偏移、连续阴影、颜色反转顺序、4px 标准差及复选框切换后的清除和恢复。每个状态在 Chrome 与两种 Rust 宿主上对照三个 96×96 区域。零模糊用例还通过 `--script` 对照两个脚本宿主。RVUI LayerFilter 新增 tag 2，使用阴影的文档需要新版宿主。

### 软件多层背景

矩形 div 布局盒支持由 2 至 15 张渐变图组成的 background-image 列表或纯图像 background 简写。第一张位于最上方，独立 background-color 位于最下方。使用横向或纵向线性渐变、椭圆径向渐变和等宽高盒中的锥形渐变。各图必须使用 2 至 256 个严格递增的归一化色标。单独使用 background-image:none 保留底色，background 简写会重置旧图层。不支持混入 URL、重复图案、同位置硬色标或为每层单独指定尺寸及位置。图层需要软件渲染，延续 CSS-43 的可见溢出限制，当前对照均使用 overflow:hidden。RVUI 使用 Effects 的图像标记 4 和 LayerField 的线性标记 2，旧标记不变。

`tools/css-compat/background_stack_bytes.py` 验证显式 8 位颜色的叠放顺序、透明底图、清除与恢复。独立严格探针 `background_stack.py` 保留百分比透明度差异。第三个 96×96 区域在初始和恢复状态下，Chrome 将 50% 红色渐变叠在蓝底上，红通道 127 和 128 各占一半。Ruvis 0.2.3 以 8 位颜色绘制，红通道为 128。两种 Rust 宿主各有 4608 个差异像素，区域 MAE 为 0.1667，清除后恢复一致。此探针当前未通过。

Ruvis 已登记 CSS-47。`tools/css-compat/background_precision.py` 独立比较 Chrome 中 50% 和 128/255 透明度、纯色、单层渐变和透明上层叠加。只有 50% 渐变出现两个红通道值，移除透明上层或横移 1px 均不改变两种像素的数量。没有在 Ruvue 添加颜色补偿。

### 线性渐变和透明度遮罩

软件绘制的矩形 div 可使用轴向和角落关键字线性渐变作为背景或单层透明度遮罩。角落方向按盒子宽高计算，支持交换方向关键字。任意斜角仍保留诊断。

`tools/css-compat/linear_masks.py` 对照水平、负四分之一圈和无单位零角度的遮罩，验证清除与恢复。两种宿主各两种模式均与 Chrome 一致。独立严格探针 `linear_fields.py` 仍未通过。96×64 盒子初始及恢复时，对角遮罩有 17 个差异像素，对角背景有 1502 个，RGB 通道最大差值均为 1。水平遮罩及清除后的三个区域均一致。

Ruvis 0.2.3 在 Windows 上为部分文字节点扩大墨迹裁剪区（CSS-43）。文字背景仍需受限的裁剪区。普通面板自身的背景按盒边界裁剪，允许子元素可见溢出。`layers.py` 额外逐像素检查盒间空隙与尾部空白。

### 显式继承尺寸

支持尺寸声明的非根盒可对宽、高及最小和最大尺寸使用 `inherit`、`initial` 和 `unset`，包含水平书写模式下的逻辑别名。继承父元素已解析的字号相对长度，百分比仍由子元素的包含块确定。尺寸属性默认不继承。`@supports` 识别以上三个关键字。原有固有尺寸及包含块限制仍适用。

`tools/css-compat/dimension_inherit.py` 比较父元素字号变化、百分比基准变化、最小宽度继承及复原。

### 全局关键字分项检查

`tools/css-compat/properties.py <CLI> <输出.csv> --wide --check` 在原 496 个属性探针基础上，对常规样例通过的属性，按同一个标签再分别检测五个全局关键字。空列表示未探测。`--check` 仍只核对原有样例和诊断。关键字列记录编译结果，未验证级联或绘制。

| 已通过常规样例的 218 项 | initial | inherit | unset | revert | revert-layer |
| --- | ---: | ---: | ---: | ---: | ---: |
| 尺寸继承后 | 141 | 44 | 138 | 218 | 218 |
| Flex 和盒模型补齐后 | 156 | 53 | 154 | 218 | 218 |
| 间距与定位补齐后 | 156 | 89 | 154 | 218 | 218 |
| 对齐属性补齐后 | 165 | 98 | 163 | 218 | 218 |
| Grid 轨道和放置补齐后 | 178 | 113 | 176 | 218 | 218 |

`flex`、`flex-flow` 及其长属性、`aspect-ratio` 和 `contain` 复用支持范围内的布局字段，逐个继承或复位。另补齐 `box-sizing`、圆角和阴影的初始值与非继承重置。`flex_keywords.py` 验证方向切换、伸缩基准和内边距对宽度的影响。两类宿主各两种执行路径共 36 个区域与 Chrome 一致。

### 间距和定位的显式继承

`margin`、`padding`、`inset` 和面板的 `gap` 支持在简写与对应长属性上显式继承。逻辑边按子元素的书写方向映射。父元素字号相对长度在继承前计算，百分比保留给子元素。四边简写按顶层值拆分，覆盖时清除旧的视口计算。存在显式布局继承的分支在合并父样式时额外比较布局和计算值，避免状态切换后复用旧间距。

`spacing_keywords.py` 比较父字号和内边距、列间距、逻辑外边距的初始、切换和复原状态。独立单测另覆盖负外边距、自动定位、双向映射及视口覆盖。

### Flex 与 Grid 对齐

`place-items`、`place-content`、`place-self` 及其六个长属性支持显式继承与重置。位置值前的 `safe`、`unsafe` 按轴解析，例如 `place-items: safe center unsafe end`。单个位置值在两个轴上使用同一修饰符。内容分布、拉伸和自动值不能添加安全修饰符。`@supports` 与样式计算共用值解析。未覆盖 legacy、left/right 和 first/last baseline。

`alignment.py` 比较 Grid 子项继承、Flex 对齐重置和子项宽于容器时的安全回退。两类宿主、各两种执行路径，初始、切换、恢复共 36 个区域与 Chrome 逐像素一致。

### 容器查询的布局依赖（CSS-46）

`tools/css-compat/container_boxes.py <Ruvis crate 目录> --browser <Chrome 可执行文件>` 在仓库的 target 目录构建独立探针。需要候选接口 `layout-boxes 1`，注册表 0.2.3 尚无该接口。探针比较布局完成后、变换前的内容盒，另外验证首次布局前、切换隐藏前后和离屏查询。该测试不计入 CSS 属性接受数。

在候选 d59f243 和 Chrome 上，比例 1.25 时固定宽、离屏、小数宽、百分比宽和固有宽度的普通盒内容宽度分别为 300、300、299.75、280、180 逻辑像素。Chrome 启用 `container-type:inline-size` 后，最后一项降为 0，其他四项保持原值。读取布局结果不能替代尺寸隔离。当前仍保留 `@container` 诊断，包括 Bulma 的命名查询。后续需按祖先顺序处理查询、布局更新与失效，不能用窗口宽度代替容器宽度。

### Grid 轨道与放置

显式轨道、命名线、区域、隐式轨道、自动放置与网格线按长属性继承。`grid-template` 重置时保留隐式轨道，`grid` 同时重置自动放置与隐式轨道。`grid-area` 的重要性展开到四条起止线。命名线和区域在共享宿主与专用编译宿主间使用同一组结构化值。

显式结束线在起始线被覆盖时保持原位置，只有显式 `span` 随起点移动。保留相等或反向的正整数线号，由布局引擎按网格放置规则处理。`grid_keywords.py`、`grid_lines.py`、`grid_implicit.py` 覆盖两个宿主各两种执行路径，三个状态共 108 个区域与 Chrome 像素一致。命名线与区域继承另由 `grid_named.py` 覆盖。

`grid_named.py` 比较重复命名线、命名区域和命名跨度。Rust 的 rust-view、static-rust 与脚本的 shared、compiled 各执行初始、切换、恢复三个状态，共 36 个区域与 Chrome 像素一致。RVUI 的 LayoutValue 新增标签 3 存储命名信息，标签 0 至 2 保持原编码。解码校验字段种类、线号范围、矩形边界、区域重名和重叠。含标签 3 的文档需要新版宿主。

### 横向进度条与伪元素

`appearance:none` 下，轨道与填充使用普通布局盒，数值仍由原生 progress 管理。原版 daisyUI 的 [进度条对照](../tools/css-compat/progress.py) 在两宿主均与 Chrome 整图 RGB 一致。[动态对照](../tools/css-compat/progress_parts.py) 覆盖四条执行路径和六个状态。`--moz` 仅用独立样例验证别名与 Chrome 等效填充选择器对齐，未验证 Firefox。系统外观只检查退出自定义绘制。

相对命名网格批次，六库 101 项导入、11 项样式、Chrome 69 帧、Gallery 12 帧与稳定后 6 帧均通过原断言。59 个用例仍有警告，52 组共 1979 条，原为 2033 条。进度部件从 84 降至 6 条，剩余为 Bulma 的 `::-ms-fill`。强制颜色从 528 增至 552 条，来自此前被跳过的规则。daisyUI 主样本进度部件从 24 降至 0 条，强制颜色从 264 增至 276 条。未定进度动画和系统配色仍需单独验证。

### 焦点可见性别名

`:-moz-focusring` 在伪类位置归一为 `:focus-visible`，保留类名大小写。[关联选择器测试](../tools/css-compat/relations.py) 在两种宿主逐次 Tab 检查后代、子节点、相邻节点、继承变量与恢复。旧拼写用独立样例验证，Chrome 对照使用标准拼写。未验证 Firefox 像素等价。

相对进度条批次，六库 101 项导入、11 项样式、Chrome 69 帧、Gallery 12 帧和稳定后 6 帧仍通过。59 个用例保留 1961 条警告，共 53 组。厂商焦点选择器从 69 降至 41 条，另暴露 10 条轮廓诊断（文本上的 0、none、auto 和不支持的轮廓值）。daisyUI 主样本减少 1 条焦点诊断，新增 1 条轮廓诊断。选择器匹配与轮廓绘制分开计数。

### 普通文本与面板轮廓

[轮廓对照](../tools/css-compat/outline.py) 用 Rust 和脚本两种入口分别运行 required、off。初始、切换和恢复时，两个原生宿主整图一致，Chrome 对照排除平台复选框的轮廓测试区域 RGB 零差。覆盖普通文本外偏移、0 清除、面板负偏移、currentColor 和恢复。另以单测核查简写顺序、缺省值、继承、重要声明及无效值。

六库 101 项导入、11 项样式、Chrome 69 帧、Gallery 12 帧和稳定后 6 帧通过原断言。相对焦点别名批次，53 组警告从 1961 降至 1955，59 个用例仍有警告。轮廓从 10 条降至 4 条，daisyUI 主样本从 1 条降至 0 条。剩余值均为 `1px dotted ButtonText`。普通盒外轮廓接口只提供实线宽度和颜色，Canvas、Vector 的虚线绘制不能直接替代。系统色也需真实调色板。

### 间距条件与简写恢复

[间距条件对照](../tools/css-compat/spacing_queries.py) 检查 gap 别名、单轴值、逻辑内边距、负外边距、定位及无效值的否定分支。Rust 与脚本各两种宿主，三帧三块区域共 36 次与 Chrome 的 RGB 对照均零差。函数表达式条件保留诊断。外部 CSS 恢复反例验证无效 gap 第二项和 padding 第三项均不会覆盖此前有效边值。

六库 101 项导入、11 项样式、Chrome 69 帧、Gallery 12 帧及稳定后 6 帧通过。相对普通文本轮廓批次，53 组共 1955 条警告的样本与位置不变。

### 媒体条件逻辑

[方向与逻辑组合](../tools/css-compat/orientation.py) 的默认模式和 `--logical` 模式分别验证四种宽高。两种宿主共 16 帧与 Chrome 整图 RGB 零差，覆盖正方形、断点两侧、媒体类型取反、范围取反及嵌套交并。未知环境条件继续诊断。此项不提供尺寸隔离或容器查询。

六库 101 项导入、11 项样式、Chrome 69 帧、Gallery 12 帧与稳定后 6 帧通过。与间距条件批次逐组比较，53 组共 1955 条警告的样本与位置不变。

### 背景空层、末层底色与双位置色标

[空层测试](../tools/css-compat/background_slots.py) 在 Rust 和脚本双宿主的 36 个区域对照中均与 Chrome RGB 一致。背景图清空后保留独立底色，简写省略底色时重置。末层之前出现颜色、图像属性混入颜色、重合或逆序色标均保留诊断。

[渐变测试](../tools/css-compat/layers.py) 的 `--paired` 模式沿用原阈值。双宿主初始和恢复时，96×96 圆锥渐变各差 1356 个像素，径向渐变各差 679 个像素，通道峰值均为 1。线性遮罩和移除帧零差。仅验证软件路径。

六库 101 项导入、11 项样式、Chrome 69 帧、Gallery 12 帧和稳定后 6 帧通过。相对媒体逻辑批次，53 组共 1955 条警告的样本与位置不变。

### 原子行内盒尺寸

[尺寸对照](../tools/css-compat/atomic_sizing.py) 在同一页面比较行内伸缩、nowrap 溢出和真实 Flex。修复前首帧行内伸缩差 2048 像素，nowrap 差 672 像素，Flex 对照零差。修复后加入自动外边距，Rust 和脚本双宿主 36 个区域均与 Chrome RGB 一致。

[换行对照](../tools/css-compat/atomic.py) 仍失败。两宿主的第一区域初始、切换和恢复分别差 320、640、320 个像素。父级字体行框问题继续关联 Ruvis CSS-42，保留原断言。

六库 101 项导入、11 项样式、Chrome 69 帧、Gallery 12 帧和稳定后 6 帧通过。与前一批比较，53 组共 1955 条警告的样本与位置不变。

### 滚动条、进度填充和占位状态

以 80b49b5 的 53 组 1955 条为基线，六库共 101 个导入用例，58 个仍有警告，50 组共 1865 条。减少的 90 条来自旧式占位状态 72 条、滚动条部件 12 条、进度填充 6 条。Tailwind 主样本 27 条，daisyUI 主样本 647 条。诊断减少只说明原片段进入相应语法或计算路径。

- [滚动条](../tools/css-compat/scrollbar_parts.py) 通过宿主 bars 开关隐藏和恢复滚动条，滚轮仍能改变内容位置。隐藏阶段整块视口与 Chrome 逐像素比较，显示阶段保留平台滑块外观差异，并核对内容、滑块所在边缘和宿主一致性。RVUI Paint 原滚动链字节的低位仍表示 contain，第二位表示隐藏。旧的 0 和 1 编码不变。
- [进度填充](../tools/css-compat/progress_parts.py) 用独立样例对比 MS 选择器和 Chrome 的 WebKit 填充部件。原生外观切回只验证自绘退出，不宣称未定进度动画一致。
- [占位状态](../tools/css-compat/hint_state.py) 用 Chrome 标准状态核对空值、聚焦、输入、空格和清空过程的宽高及颜色，控件颜色与提示文字单独断言。三项均覆盖 Rust 和脚本的开发、编译路径。

### 绘制回退与单选指示器

[绘制回退对照](../tools/css-compat/paint_reset.py) 直接引入外部 CSS，核对无效变量胜出时边框、阴影和背景的最终像素，仅重置相关属性。Rust 和脚本的开发、编译宿主在初始、切换和恢复三态各比较三个区域，36 次 RGB 零差。逻辑圆角另有样式计算测试。保留变量诊断，未通过警告数量判断回退效果。

[单选指示器对照](../tools/css-compat/select_indicator.py) 检查标准选择器和旧式别名、重要性、控件尺寸、隐藏状态下的选择与恢复。Chrome 使用 base-select 展示标准指示器，Ruvue 使用原生箭头。各自对比显示与恢复时的图标区域，隐藏时要求该区域纯白，原生开发和编译宿主还需整图一致。未要求两个引擎的箭头字形相同。

单选部件诊断从 69 降至 48，剩余为 ::picker(select)。原本被跳过的图标规则内新增 12 条 forced-colors 媒体查询诊断，默认依赖下从 552 升至 564。六库从 1865 降至 1856 条，50 组，58 个样本带警告。Tailwind 和 daisyUI 主样本仍为 27 和 647 条。旧式别名进入选择器路径不表示未匹配的边框或底色已经支持。

</details>
