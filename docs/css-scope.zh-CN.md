# 面向 Ruvis 的 CSS Lite 范围

[原生动画轨道与渲染器要求](css-motion.zh-CN.md)

[English](css-scope.md) · 简体中文

Ruvue 的 Ruvis 后端已实现下列 CSS 子集。

在普通块布局中，宽度为自动的按钮、行内块和行内弹性容器会在最小内容宽度允许的范围内收缩到可用行宽。文字默认可以换行，也遵循继承或显式设置的 `white-space`。指定宽度或在弹性、网格布局中使用时，仍按相应的尺寸规则处理。

## 基础语法

领域 | 已接受子集 | 边界
---|---|---
Selectors / 选择器 | `:root`, `div`, `div.a.b`, `.class`, `class="a b"`, `:class="{ dark: dark }"` | 支持 `.field:focus-within .bar` 等后代选择器。每个空格要求前一项匹配严格祖先。
Variables / 变量 | `--name`, `var(--name)` | 向下继承，支持嵌套引用与回退。
Sizing / 尺寸 | `width`, `height`, `min/max-width`, `min/max-height` | 仅非根节点。逻辑像素、0、百分比、auto。窗口尺寸用属性设置。
Spacing / 间距 | `padding`, `margin`, `gap`, `row-gap`, `column-gap` | 非负像素、0 或百分比。内外边距有四边长属性。gap 支持单值或双值。
Placement / 定位 | `position: relative/absolute`, `top/right/bottom/left`, `aspect-ratio` | 物理方向偏移。
Flex | `display: flex`, `flex-direction`, `flex-wrap`, `flex-grow`, `flex-shrink`, `flex-basis` | 默认横排。
Alignment / 对齐 | `align-items`, `align-self`, `align-content`, `justify-content` | 支持 start、end、center、stretch、flex-start、flex-end。内容对齐另支持 space-between、space-around、space-evenly。
Grid | `grid-template-{columns,rows,areas}`, `grid-auto-{columns,rows,flow}`, `grid-area`, `grid-row`, `grid-column` | 显式及隐式轨道支持 px、%、auto、fr 和简单 minmax()。行列支持 dense、命名线、正负序号、跨度和 start/end 长属性。
Paint / 绘制 | `background`, `background-color`, `border-radius` | 支持十六进制、命名色、rgb() 和 rgba()。统一或独立像素圆角，不代表裁剪子节点。
Text / 文本 | `color`, `font-size`, `font-weight` | 继承 RGB、像素字号和 1–1000 整数字重。
Motion / 动效 | `transition: background-color 160ms` | 支持逗号分隔的过渡列表，时长用 ms 或 s。

## 布局与绑定

[样式示例](../crates/ruvue-backend-ruvis/examples/Styles.rv) 需要 Ruvis 的 `native-style` 第 1 版。CSS 在启动前完成编译。运行时根据父节点样式、动态类开关、控件状态和系统外观选择预编译结果。

- `gap` 双值按行、列排列。`inset`、`margin`、`padding` 按 CSS 顺序支持一至四值。负像素和负百分比仅适用于外边距与偏移。后写的长属性覆盖已展开的简写。
- `flex` 支持 `none`、`initial`、`auto` 和一至三个分量。网格支持带命名线的 `repeat(n, tracks)`，每轴最多展开 256 条。区域由等宽的引号行组成，用空格分隔单元格，点表示空位。每个区域必须是矩形。
- `display: none` 隐藏非根子树并保留实例状态。`v-if` 移除实例。容器支持 `display: block`。项目和自身对齐支持 `baseline`。Ruvis 使用排版后的文字基线。`window` 显式设置 `display: flex` 时默认横排，未声明时默认纵排。
- `box-sizing` 在普通内容、文本输入框和多行文本框中默认为 `content-box`。窗口、按钮、下拉框和选择指示器保留 `border-box`。旧版固定尺寸面板若要将内边距和边框计入指定尺寸，请显式设置 `box-sizing: border-box`。用 `border-width` 的一至四个像素值或各边长属性设置宽度，用 `border-color` 的一至四个颜色值按上右下左分配，或使用 `border-left-color` 等长属性。包含机制支持 `contain: none | layout | paint | content`，其中 content 对应 layout 与 paint，不提供尺寸隔离。
- `overflow` 支持一个值或按 x、y 排列的两个值，可用 `overflow-x`、`overflow-y` 覆盖。visible、hidden 和 clip 不启用滚动，显式 visible 允许子节点在对应轴越界绘制并接受命中。普通容器默认可见。另一轴为 hidden、auto 或 scroll 时，visible 计算为 auto，clip 计算为 hidden。需要裁剪时显式使用 hidden 或 clip。auto 和 scroll 分别按轴启用滚动，均按 Taffy Scroll 预留空间。`scrollbar-width` 只控制预留宽度，auto 和 none 为 0，thin 为 8px，也可使用 CSS Lite 扩展的非负像素值。它不绘制滚动条。
- 滚动面板可通过 `::-webkit-scrollbar { display:none }` 隐藏浮动滚动条，保留滚动操作。block、initial 和 unset 恢复宿主设置（`scrollbars="auto"` 启用滚动条）。尚不支持轨道和滑块绘制样式。
- 单选 select 的 `::picker-icon` 与别名 `::-ms-expand` 指向原生指示器。display 为 none 时隐藏，block、inline、initial 和 unset 在外观允许时恢复。此子集只改变指示器可见性，保留选择框的布局和交互，尚不支持任意图标内容、base-select 外观或弹出面板样式。
- [Tracks.rv](../crates/ruvue-backend-ruvis/tests/fixtures/parity/Tracks.rv) 的原生几何测试覆盖跨列区域、命名线、隐式轨道、非对称边框与双轴预留。
- 块布局的 `float` 支持 none、left、right，`clear` 另支持 both。在声明 `display: block` 的容器中，普通 `text` 设置 `white-space: normal` 后按同级浮动的边缘逐行绕排。显式布局、独立格式化上下文和绝对定位保留自身规则。
- 普通 `text-align: start | end | left | center | right` 仅对齐文字并取消继承的块对齐。`-webkit-left`、`-webkit-center`、`-webkit-right` 及对应的 `-moz-` 值还启用传统块对齐。`auto` 恢复默认。
- `flex-wrap: balance` 可与 wrap 或 wrap-reverse 组合，顺序不限。`flex-line-count` 接受 1 至 65535 的整数，默认 1。平衡布局将其作为最少行数请求。多行布局按此分摊确定的交叉轴测量空间，普通 wrap 不强制分行，nowrap 忽略它。
- [Flow.rv](../crates/ruvue-backend-ruvis/tests/fixtures/parity/Flow.rv) 验证浮动、清除浮动、块对齐，以及四个等宽子项的 3+1、2+2 和反向 2+2 排列。

### 动态类与内联样式

- `:class="['meter', { active }]"` 支持字符串字面量、对象简写、数组和两个分支的类名均可静态确定的条件表达式。参见[作用域、权重和声明顺序](stylesheets.zh-CN.md)。
- `:style="[{ width: '80px', flexGrow: 0 }, { width: n + 'px', backgroundColor: tint }]"` 接受静态键对象、简写和数组。后一个对象覆盖同名键。单个对象内重复键报错。可用 `flexGrow` 或带引号的 `'flex-grow'`。样式表仍写连字符名。空字符串或表达式结果为 null 时恢复样式表值。
- 在 `div`、`button` 和独立文字框上使用 `:style="{ borderRadius: radius }"` 绑定单个非负逻辑像素数值或 px 字符串。不支持百分比。空字符串恢复样式表圆角，物理角与逻辑角的 `!important` 声明优先。普通文字框可绘制实线圆角边框，仍不支持背景填充。
- 支持宽高及其最小最大值、四向偏移、统一 padding、margin、gap、flex 三个分量，以及面板背景和可继承的文字颜色。颜色使用 #RGB、#RRGGBB、#RRGGBBAA 或 transparent。
- 长度优先用显式 px 或百分数字符串。已有动态数值仍按逻辑像素处理，迁移时先把长度改为带单位的表达式。flex-grow 和 flex-shrink 保持无单位数值。静态样式表非零长度必须有单位。

## 绘制、文本与交互

- `outline: auto` 保留原生键盘焦点环。提供可见的 `:focus-visible` 替代样式后可用 `outline: none`。已获键盘焦点的控件在同目标按压时保留焦点样式。
- 兼容伪类 `:-moz-focusring` 复用 `:focus-visible` 的输入方式判定和焦点状态。`::-moz-focus-inner`、`::-moz-focus-outer` 两种绘制盒仍未支持。
- 实线轮廓的宽度、样式、颜色可任意排序。宽度缺省为 medium，thin、medium、thick 分别为 1、3、5 逻辑像素。颜色缺省为 currentColor，样式缺省为 none。简写重置三项，独立偏移保持不变。支持分项 inherit、initial、unset。仅支持原生焦点环形式的 auto，不支持虚线或点线。
- 面板和普通文本盒的实线轮廓支持带符号的逻辑像素偏移。正值留出间距，负值向内绘制，省略或设为零时紧贴边缘。不改变布局或命中范围。
- 普通文本支持实线边框、带符号的像素字距、四字节 OpenType 特性和可变字体轴。字距和字体设置可继承，使用 `normal` 重置。编辑器不支持这些排版扩展。按钮的 `appearance: button` 使用按钮主题，显式背景和边框仍由作者控制。
- 非模态文档的 Tab 导航到达边界时移出焦点，模态范围内保持循环。
- 使用 `.field::placeholder { color: var(--hint); }` 单独设置输入提示的颜色。伪元素前可带状态，如 `.field:disabled::placeholder`。颜色可使用 currentColor 或从编辑器继承，opacity 与颜色自身的透明度相乘。占位符局部自定义属性不影响输入正文。暂不支持单独修改占位符字体及布局。
- 双冒号伪元素 `::-webkit-input-placeholder`、`::-moz-placeholder` 和 `::-ms-input-placeholder` 使用同一占位符级联。单冒号 `:-moz-placeholder`、`:-ms-input-placeholder` 按 `:placeholder-shown` 匹配控件自身，包括已聚焦的空输入框。使用当前状态模型，不模拟历史浏览器的焦点差异。
- 单行 input 使用 CSS 字体、字重、颜色、行高、方向、边框和布局内边距。未指定内边距时为零。参见[同源 CSS 对照](css-parity.zh-CN.md)。

- 透明色使用 `transparent` 或 `#RRGGBBAA`。面板支持 `border: 1px solid #abc`、`border-color`、从左上角顺时针排列的一至四个圆角值、各角独立长属性和多层外阴影，例如 `box-shadow: 0 8px 16px #00000024, 0 0 2px rgba(0, 0, 0, 0.12)`。第一层位于最前。可同时使用多层内阴影，第一层内阴影位于其他内阴影上方，如 `box-shadow: 0 0 0 1px #000 inset`。内阴影从边框内缘向内绘制，偏移和模糊半径必须为零，正扩展距离形成内描边，零扩展时该层无绘制。只有在替代焦点提示清晰可见时才使用 `outline: none`。每层需有横纵偏移，可选非负模糊半径和有符号扩展距离，长度单位为 px。省略颜色或填写 `currentColor` 时取级联后的文字颜色及透明度。`inset` 可在颜色或长度组前后，但不能拆开连续长度。`none` 清除全部阴影。子节点绘制弹层阴影时，在 dialog 上设置 `overflow: visible` 允许阴影延伸。
- 文本继承逗号分隔的 `font-family`、正像素 `line-height`、`text-align`（start、end、left、center、right）和 `white-space`（normal、nowrap）。单行 `text` 可设置 `text-overflow: ellipsis`。折行与省略互斥。
- 每个类可跟一个 `:hover`、`:active`、`:focus`、`:focus-within`、`:focus-visible` 或 `:disabled`。悬停、激活和焦点包含状态沿祖先链传播。通过 `disabled` 或 `:disabled="locked"` 禁用。每个类和伪类各增加一级优先级，同级按源码顺序覆盖，绑定样式最后应用。
- `color-scheme: light dark` 跟随桌面外观，子树可以用 `light` 或 `dark` 覆盖。背景色、前景色与边框颜色可用 `light-dark(#fff, #123)` 选择两个字面颜色。整值 `var(--name, fallback)` 支持继承与局部覆盖，引用变量环时报错。

支持 `light dark` 与 `dark light`，两者在当前有明确明暗偏好的桌面上均跟随系统。`normal` 使用宿主默认外观。`system` 仅作为旧写法保留。

```sh
ruvue preview crates/ruvue-backend-ruvis/examples/Styles.rv --backend ruvis
ruvue test crates/ruvue-backend-ruvis/examples/Styles.rv --backend ruvis --scenario crates/ruvue-backend-ruvis/examples/styles.json --json
```

## 合成与响应式布局

[响应式示例](../crates/ruvue-backend-ruvis/examples/Responsive.rv) 使用编译期的 [cssparser](https://docs.rs/cssparser/) 读取样式表、规则和声明，[cssparser-color](https://docs.rs/cssparser-color/) 处理颜色。Ruvue 校验支持范围并生成 Ruvis 参数。运行时选择预编译样式，计算尺寸，动态 `:style` 仍限于上文列出的值。

- `window` 默认纵向排列，普通 Flex 容器默认横排。`flex: 1` 展开为 `1 1 0%`。默认文本大小为 16 逻辑像素，`rem` 使用根字号，初始基准为 16 像素。自定义属性在声明层解析引用后继承。
- 独立窗口按 html（也匹配 :root）、body、window 的顺序分别计算层叠与继承。根元素初始字号为 16px，rem 始终以 html 的计算字号为准，body 或 window 的字号覆盖不会改变该基准。文档选择器匹配时，html 和 body 分别生成块盒，支持作者指定的外边距、内边距与边框。根元素建立独立格式化上下文，根背景只在画布绘制一次。根背景透明且没有背景图时改用 body 背景。宿主初始外边距为零。文档滚动和背景图定位仍不完整。字号中的 em 和百分比以父字号为基准。其他 em 长度和百分比行高按元素最终字号计算，包括变量替换和支持的 calc 表达式。
- 独立文档的底色在所有 CSS 背景下方。浅色外观下默认白色，系统偏好深色或根元素 `html` 仅指定深色方案时为 `#121212`。`body` 和局部元素的 `color-scheme` 不改变这层底色。显式背景仍按原声明绘制，透明背景会透出底色。该行为依赖 Ruvis 的 `viewport-background` 第 1 版。
- 选择器开头的 :is()、:where() 可接收类型、静态属性测试和 :root 的列表。前者采用参数的最高优先级，后者不增加优先级。原生控件的 disabled 存在性测试跟随运行时禁用状态。尚不支持任意绑定属性和通用复合参数。
- `calc()` 支持同类量加减、标量乘除和括号。宽高、上下限和偏移支持 `vw`、`vh`。百分比与其他长度混算要求可推导父内容尺寸，基于声明值和固定内边距计算，无法跟踪后续 Flex 分配或动态绑定的尺寸变化。
- 静态数学函数 `abs()`、`sign()`、`hypot()`、`mod()`、`rem()`、`atan2()` 要求参数同为数值、绝对长度、角度或时间。`sqrt()`、`pow()`、`log()`、`exp()` 和单参数反三角函数接受数值。`sin()`、`cos()`、`tan()` 接受角度或弧度数值。数学表达式可使用 `pi` 和 `e`。变量替换后按有限 f32 求值。未决百分比、视口基准、正切奇点及非有限结果超出此范围。特性查询使用独立语法，尚未对这些函数求值。
- 支持最多 32 个不同的逻辑像素断点，允许小数，如 `@media (min-width: 600px)` 和 `max-width`，也支持 `(width >= 40rem)`、`(width <= 768px)`。媒体查询中的 em、rem 按初始字号 16px 换算。宽度查询包含边界。嵌套条件和 `and` 取宽度范围与动效偏好的交集，可带 `screen and` 或 `only screen and`。
- 媒体条件支持 not、and、or 和嵌套括号。同层混用 and 与 or 需显式分组，媒体类型后的 or 也需括号。not screen and (...) 对整个分支取反。编译时复用现有宽高、宽高比、方向、分辨率、配色和减少动态效果条件，按 f32 相邻值处理开区间。最多 32 层条件和 128 个展开分支。未知环境条件即使置于否定中也保留诊断。
- `@supports` 支持括号和 `not`、`and`、`or`，覆盖部分显示模式、控件外观、溢出和颜色测试。颜色判断复用绘制时的解析器。条件为假时跳过整个块及其关键帧，未知查询语法保留诊断。
- 间距条件支持 gap 和单轴长属性（含 grid- 别名）、margin、padding 及其水平书写模式下的物理和逻辑属性，以及 inset 和四个物理边。检查参数数量、负值、百分比、固定长度、em、rem、零值、全局关键字和适用的 normal、auto。vw、vh 仅用于边距、内边距及定位。函数表达式条件仍保留诊断。外部样式中的无效 gap、padding 简写整体跳过，不能只应用有效的前几项。
- `:is()`、`:where()`、`:not()` 的复合参数可组合静态属性、类和类型，属性值可用 ASCII 字母、数字、下划线、连字符和空字符串，支持 `=`、`~=`、`|=`、`^=`、`$=`、`*=` 及 `i`、`s` 标记，嵌套上限为 16 层。运行时按实际挂载顺序计算单选、复选的 `:checked`、`:has(复合选择器)`、`:has(> 复合选择器)`、相邻及后续兄弟关系。状态键最多容纳 10 个不同的关系条件。暂不覆盖 `:has()` 内任意关系链、连续兄弟组合、没有独立场景节点的行内片段及任意动态属性匹配。
- 自定义属性允许空值。直接声明的 `revert`、`revert-layer` 在变量和动画求值前按同名属性回退，尚未把所有简写拆成单项。静态表达式支持角度与时间的量纲检查。Flex/Grid 子项支持 inline-flex、inline-grid 和 inline-block 块化，当块容器的常规流子项均为行内原子盒时，默认按钮与 inline-flex、行内 SVG、垂直居中项均使用父级字体的基准行框参与对齐。块级流中的按钮自动宽度按内容计算。显式 display 声明控制按钮外部布局。混合行内排版仍有限制。
- 渲染器声明 `background-color-clip=1` 时，`background-clip: border-box | padding-box | content-box` 选择纯色背景的绘制范围。`background` 简写重置该范围，`background-color` 保持该范围。内层裁剪不支持渐变和背景图。边框、前景、子项和命中区域保留自己的几何范围。
- 块容器的文档流子项全部为原子行内盒时，盒宽不参与 Flex 伸缩，自动外边距按零处理，align-self 不改变行内基线。nowrap 时超宽内容可以溢出。启用 `inline-middle` 后，`vertical-align: middle` 将外边距盒的中心放在父级基线以上半个父字体 x 高度处。真正的 Flex 和 Grid 子项仍按对应布局处理。混排及其他垂直对齐方式仍有限制。
- 统一边框支持 solid、hidden 和 none。三色轴向渐变可省略方向和位置，色标须从 0 到 1 严格递增。统一边框颜色和轮廓色可显式使用 `currentColor`。
- 普通场景文字通过 OpenType 支持字偶距、数字字形、连字与小型大写字母。显式特性标签优先，效果取决于字体。大小写变换采用 Unicode 映射和基础词首大写规则，未覆盖特定语言的特殊规则、合成小型大写及编辑器内容。
- 块容器中的相邻文字 span 可通过显式设置 `display:inline` 保留各自的行内盒。未指定显示类型的同级文字 span 一起参与行内布局。字体的上升部和下降部决定盒高，行高控制基线间距。宽高声明不改变这些非替换行内盒的尺寸。弹性和网格项目仍按各自的布局规则计算尺寸。
- 同一句内合并排版的 span 共用段落行高。显式 `line-height` 的计算值与段落行高一致时可直接使用。不同的行高需要独立的文字段度量，当前会报错。
- RVUI v12 使用 IR 46。请执行 `ruvue prepare` 一起重新生成旧视图及其宿主。
- 使用 `mask-image: radial-gradient(circle at bottom 6px right 6px, transparent 6.75px, white 7.25px)` 遮罩合成后的整个子树。圆心默认为边框盒中心，可指定 `at center` 或按任意顺序指定两条垂直的边及其像素偏移。两个颜色停点的半径须为递增的非负像素值，仅使用颜色的透明度。使用 `none` 清除遮罩。命中测试保持不变。原生子窗口不支持遮罩。
- `z-index: auto` 允许符合条件的定位装饰参与外层的绘制排序。显式零会隔离子树。此规则限于具有正层级、不参与指针命中的定位叶子装饰，并且不能跨越裁剪或合成边界。
- 支持分组 `opacity`、兄弟间整数 `z-index`、水平或垂直双色 `linear-gradient()`。变换按 `translateX(8px) rotate(5deg) scale(0.9)` 顺序书写，各项可省略。平移也可用 translate、translateY 或[零深度 translate3d](css-motion.zh-CN.md)。以中心为原点，命中采用逆变换。
- 过渡时长保留亚毫秒精度。在起始时刻，`0.01ms` 显示初始值，`0ms` 立即采用目标值。
- `transition` 支持面板 `background-color`、统一的 `border-color`、文字及 SVG `currentColor` 的前景 `color`、透明度、变换、宽度和高度。各属性分别支持缓动关键字或三次贝塞尔曲线。RGB 和 RGBA 在预乘 sRGB 空间插值。中途改目标时，从当前采样颜色按声明时长重新过渡。各边独立颜色和渐变色标不参与插值。使用 `transition: none` 停止过渡。

## 验收

每项新增能力都要覆盖正反编译用例，在 640 和 840 两种宽度检查 `tree`，在 1× 和 2× 对比 `render`，通过 `test` 回放相关交互。明确诊断不支持的组合。

### 键盘导航

使用 `.action:focus:input-modality(keyboard)` 在窗口处于键盘导航模式时设置焦点元素的样式。Ruvue 扩展选择器 `.action:focus-visible:input-modality(keyboard)` 还要求匹配 `:focus-visible`。按下指针会退出键盘模式，即使同一元素仍匹配 `:focus-visible`。悬停和显式聚焦本身不改变导航模式。导航键可在焦点不变时恢复样式。请保留清晰可见的键盘焦点提示。

直接通过 `<style src="...">` 引入的 CSS 遇到不支持的选择器分支、规则或声明时可局部恢复，警告输出到标准错误。内联样式和嵌套 `@import` 保持严格检查。参见[六库兼容目标、回归步骤与验收范围](../tools/css-compat/README.md)。

静态工具类 `sm:px-8` 可匹配 CSS 转义选择器 `.sm\:px-8`。通过 `:data-theme="dark ? 'dark' : 'light'"` 可在运行时切换样式表中的属性等值规则。Ruvis 的实线外描边紧贴边框，尚不支持正偏移。直接引入外部 CSS 时会警告并跳过正偏移声明，严格模式会报错。两种路径均不生成补偿阴影。

水平书写模式下，逻辑内外边距在变量替换后按计算出的方向映射到物理边。双颜色 `color-mix()` 支持 sRGB、线性 sRGB、OKLab 和默认短色相路径的 OKLCH。详见[已知差异和复现步骤](../tools/css-compat/DIFFERENCES.md)。

## 解析、计算与原生交互的支持边界

以下适用于样式表声明，动态绑定的键和值仍受单独的动态样式契约限制。详见[生成的能力清单](reference/css.zh-CN.md)。

- **解析**。普通属性名忽略 ASCII 大小写，自定义属性保留原名。grid-gap、grid-row-gap、grid-column-gap 归一为对应 gap 属性。支持已映射的 WebKit Flex、变换、盒模型、appearance 和 user-select 等别名。别名仍经过标准属性校验。固定长度按每英寸 96 个 CSS px 换算 in、cm、mm、q、pt、pc。角度支持 deg、rad、grad、turn。命名颜色沿用现有颜色解析器。outline 单独的零宽度关闭轮廓，Flex 与 Grid 的 normal 间隔为零。
- **样式计算**。变量替换后按级联顺序处理 flex-flow、place-items、place-content、place-self。单值 place 简写限两轴均合法的值。静态 calc、min、max、clamp 支持数值和可直接比较的长度，比较时相对项须相同。百分比与固定长度需要布局后才能决定大小关系的表达式尚未实现。二维独立属性按 translate、rotate、scale、transform 的顺序合成。位移支持固定长度，缩放支持数值和百分比，旋转限平面内。普通 transform 列表沿用有序子集。
- **原生映射**。cursor 支持原生光标集合，auto 恢复平台选择。普通文档文字默认可选。拖选可经过按钮标签，默认不能从标签起拖。Flex 和 Grid 中相邻的直接文字组成匿名布局项。可用 user-select 控制选择。检测到 `editor-selectable` 修订 1 后，编辑器也支持这些值。禁选仍可移动插入点和输入，旧渲染器对显式编辑器规则保留诊断。overscroll-behavior 支持两个轴相同的滚轮传播策略，auto 采用 Edge，contain 和 none 采用 Contain。appearance 控制按钮主题、单选和复选控件、进度条原生绘制及单选下拉指示器。控件语义、可访问性和作者绘制仍保留。
- **底层缺口**。原生居中变换只表达正交列矩阵。非均匀缩放叠加任意角度可能产生剪切。另有以左上角为原点的 set_matrix，若用于 CSS 居中变换还需取得布局后的尺寸并处理后续尺寸变化，此项留在映射层跟进。滚动链不能分别选择水平、垂直策略，也不区分边缘回弹效果。原生光标枚举未覆盖等待、帮助等全部平台光标。上述缺口保留诊断或明确的范围限制。动画时间轴另行规划。

[独立用例](../tools/css-compat/README.md)同时覆盖生成代码的运行时行为与浏览器画面对照。解析成功不会自动计入行为验收。

## 结构状态与生成内容

- `:nth-child()`、`:nth-last-child()`、`:nth-of-type()`、`:nth-last-of-type()` 支持 An+B，包括负步长和奇偶序号。另支持 `:only-child`、`:only-of-type`、按挂载节点及文本判断的 `:empty` 和 `:has(> :nth-child(An+B))`。它们与关系选择器共用十个条件槽。正反向子元素序号支持 `of` 筛选，最多 64 个复合分支，可组合类型、类、静态属性和已支持的输入状态。同一元素同时匹配多个分支仍只计一次。暂不覆盖过滤条件内的任意关系链及模板归一化掉的空白文本。
- 复选框混合态可用 `:indeterminate`。关系选择器可读取悬停、按下、禁用、聚焦、键盘焦点与包含焦点状态。`:has()` 可组合后代、直接子元素、相邻及后续兄弟分支。`:is()`、`:where()` 和 `:not()` 中的关系条件分别计算依赖及优先级。单一复合父选择器可作为 `.outer:has(&)` 的相对参数。焦点移出时会重新计算父级与兄弟样式。
- 屏幕媒体列表按逗号分支求值，打印分支在屏幕上不生效。深浅色偏好取自宿主，独立于元素的 `color-scheme`。支持选择器能力查询。输入设备能力、强制颜色及容器尺寸仍需单独实现。
- 普通布局容器可生成 `::before` 和 `::after` 子盒，支持空字符串、单一固定字符串、静态 `attr(name)` 和 `none`。这包括直接子项含输入框等独立布局节点且没有直接非空白文字的 `span`。生成盒不参与元素序号及兄弟匹配。对于文字 span 或单个匿名文字项，简单无条件规则只声明 content 时，生成文字跟随原句排版。生成内容参与被引用的可访问名称，保留词边界空格，不进入 DOM 文本。独立样式的行内伪元素、运行时换字、计数器、控件内部伪元素、命中穿透与完整无障碍映射仍有限制。`::placeholder` 支持编辑控件占位符颜色及透明度。
- 支持尺寸及偏移的初始值恢复、无图像时的双长度背景位置简写重置。多层背景及通用属性继承仍需逐项验证。
- 支持在嵌套主体前指定祖先或兄弟条件，如 `[dir=rtl] &` 和 `.choice:checked ~ &`，也可在兄弟组合符前为嵌套来源附加状态。
- 逻辑选择器的各分支可独立匹配祖先路径，允许与外层祖先重叠。分支开头的同级条件支持 + 和 ~，可使用普通类、属性、交互状态及一组 :is() 或 :where() 复合条件。每个分支和外围条件必须同时命中同一个来源节点。连续同级关系仍有限制。目标类名支持转义冒号。
- :has() 可检查直接子元素和后代的结构位置。先在已挂载的同级元素中计算序号，再判断目标条件。
- 在横向书写模式下，inline-size、block-size 及 min/max 变体在级联前映射到宽高。最大尺寸为 none 时解除约束。尚不支持垂直书写。@supports 尺寸条件可判断简单长度、百分比、零和尺寸关键字。复合计算及未验证的全局关键字保留诊断。单关键字系统字体简写条件返回假，font-family 的显式字体族仍可用。
- 带前缀或同级关系的嵌套选择器保留目标的逻辑条件、交互状态与生成内容位置。多重连续同级关系仍有限制。
- :has() 关系条件和子元素序号的 of 过滤条件在单个复合选择器内允许一组 :is() 或 :where()。各分支可用标签、类、静态属性和已支持的状态。分支与外围状态须命中同一元素，:where() 不增加优先级。直接子元素及后代的序号可在分支前后。每个复合选择器最多展开 64 个分支，每个序号最多 64 个过滤项，仍受运行时关系槽位限制。暂不支持多组连续列表、分支内部路径或嵌套 :has()。
- 直接引入的外部样式中，缺失或循环变量没有可用回退值时仍会产生诊断。已支持的尺寸、物理偏移、背景、透明度、颜色、字体、字距、行高、文字对齐及大小写转换按 unset 计算，不再恢复较早声明的值。em 所引用的字号遵循相同规则。非法运算、替换为空后类型不匹配及其他属性仍有限制。内联样式继续严格报错。
- `:placeholder-shown` 匹配带占位符且当前投影值为空的输入框和文本域。空格算作内容。自身、兄弟节点及祖先都可依赖此状态。`::placeholder` 单独控制占位符绘制。关系选择器内的 [disabled] 按候选控件实际禁用状态判断。
- label 可保留与输入框并列的显式 span 子节点。控件前后的混合句子仍需显式文字节点。横向书写支持 inset-inline、inset-block 及各自的 start/end 长属性。translate 和 transform-origin 的单轴可通过 calc 混合百分比及像素，支持已解析的字体相对单位，尚不支持运动值中的视口相对长度。

`:dir(ltr)` 和 `:dir(rtl)` 按最近的 HTML `dir` 匹配，缺省为 LTR。动态绑定 `:dir` 支持小写字符串 `ltr` 和 `rtl`，缺省或空值恢复继承。更新后 `matches()` 和 CSS 读取相同的方向。CSS `direction` 单独控制布局。`[dir]` 只检查当前元素。暂不支持根据内容自动推断方向和在关系过滤条件中使用方向谓词。

同一元素的连续状态伪类需同时满足，嵌套规则追加的状态也参与判断。指针对照覆盖悬停、按下、释放后保留焦点和移出。`:dir()` 按伪类权重参与级联。

`:has()` 和过滤序号中的复合条件支持用 `:not()` 排除标签及 type、role、dir、lang、id、name、for、popovertarget 的静态属性选择器。标签和静态属性在绑定来源时判断。列表还可排除类名与已支持的交互状态，每项在投影节点上独立判断。排除列表内部的复合条件和包含同级组合符的多步相对路径仍保留诊断。 属性匹配仅检查编译后模板中保留的属性。独立 div、text 和 button 布局盒的字面量 popover 支持按钮触发及 `:popover-open`。auto 和 hint 依赖标准输入管线处理 Escape 和外部点击，manual 保持打开。标准输入管线还提供打开可取消、关闭不可取消的 beforetoggle 和排队派发的 toggle。

多步 `:has()` 可混合直接子元素与后代，每一层都在当前挂载树检查自身条件、序号和剩余路径。路径从末端向上求值，不跨分支拼接。每段占用一个关系槽，共用的后缀可复用，整个模板仍限制为十个不同关系谓词。

嵌套 `:has(&)` 可引用单个父选择器，引用后允许追加类、属性和已支持的交互状态。`:where()` 包裹时权重为零。复杂父路径仅支持从 `:root` 发起的后代搜索，路径内可混用直接子元素和后代。其他锚点的复杂父路径、多父选择器列表和路径中的同级关系仍保留诊断。

嵌套相邻和后续同级选择器保留来源的共同祖先路径。单分支 `:where(& ...)` 可包裹状态、同级条件与后代路径。包裹范围内各段权重为零，范围外的后代条件保留自身权重。连续同级关系及包裹内部的伪元素仍有限制。

关系选择器中的 :empty 和 :not(:empty) 按投影后的子节点及保留的文本判断，排除 ::before 和 ::after 生成盒。模板解析阶段丢弃的空白无法参与判断。RVUI v12 关系类型 0–4 和 15–17 的状态位 18 和 19 分别要求空和非空。使用这些条件的视图需要支持相应位的读取端。

嵌套后缀中的逻辑分支可引用同一作用域中的父选择器列表，例如 `&:not(&:active)` 和 `&:not(&:first-of-type, &:last-of-type)`。内部引用保留父级复合选择器、祖先路径及优先级。内外两处引用均采用列表的最高优先级。该展开暂不处理混合作用域、生成侧、紧凑排除条件和编码超过 4,096 字节的父选择器。无父级的引用仍会诊断。

映射到 div 和 span 的语义标签共享对应布局类型的默认可见溢出和内容盒尺寸计算。作者样式可以覆盖这两项默认值。

嵌套交互状态后可接复合排除、类及属性条件。宿主绑定提取后，为 CSS 保留已验证的 id、tabindex、role、aria-label、aria-current 和已支持的编辑器属性等字面值。Role::Selector 仅由后端标记，不从模板解析。动态绑定表达式不作为字面值，普通容器焦点仍受限。

相邻或后续兄弟选择器的每个来源分支可依赖一个简单后代或直接子元素条件，例如 `label:has(:checked) + .panel`。来源自身条件和后代条件必须在同一投影节点成立。相邻条件遇到下一元素即重置，后续兄弟范围限定在同一父节点。支持简单静态属性排除和嵌套单分支 :is() 的共享祖先路径。单个来源分支中的多个依赖仍会诊断。读取此类 RVUI v12 视图时，应同时处理兄弟行和祖先行上的类型 30 依赖。

原生 progress 未提供值时匹配 `:indeterminate`，数值零为确定状态。自身、支持的祖先和兄弟条件均可使用。静态 value 和 max 保留作者指定值参与 CSS，宿主生成的范围属性和隐式角色不作为作者属性。横向进度条在 `appearance:none` 下支持轨道 `::-webkit-progress-bar` 和填充 `::-webkit-progress-value`、`::-moz-progress-bar`、`::-ms-fill`。填充比例为限幅后的值除以 max，缺省或非正的 max 按 1 处理。重要声明可覆盖自动尺寸。未定进度隐藏数值填充。原生外观和未定进度动画需独立验证。

纯色 background 与 background-color 按最终文字颜色解析 currentColor，保留透明度并支持嵌套双端 color-mix()。不扩展插值空间和渐变支持。开启恢复的直引外部样式会单独诊断关键帧中未支持的属性，保留其他有效通道。内联关键帧仍按严格规则处理。

### 紧邻嵌套引用与混合尺寸

`input&` 对父选择器的目标元素增加类型条件。中间插入空格的 `input &` 要求祖先匹配。关系测试覆盖直接匹配、后代匹配、焦点变更和父列表权重。

宽高及其最小和最大限制支持在两种宿主按视口计算顶层 `min()`、`max()`、`clamp()`。参数为线性长度，列表最多 64 项。百分比需要可确定的包含块尺寸。普通流中自动宽度块可以扣除固定外边距、内边距和边框后传递已知宽度。依赖固有尺寸、受约束的包含块和不能预先折叠的嵌套比较仍需要布局阶段求值。

嵌套 `:has(&)` 支持父选择器列表，按最强父分支计算权重。父选择器可以用简单的前置同级条件限定来源。仍不支持需要额外依赖阶段的同级来源和递归 `:has()`。

已定义的空自定义属性会阻止 `var()` 回退。外部 CSS 中，支持重置的属性在替换后最终值为空时保留诊断，并按 `unset` 处理。严格样式仍拒绝该无效值。

宿主契约允许的 `aria-invalid`、`aria-expanded`、`aria-disabled`、`aria-hidden`、`aria-pressed`、`aria-required` 和 `aria-modal` 布尔绑定可驱动 CSS。存在性判断对 true 和 false 都成立。同一属性的值比较共用一个条件位，局部类与属性合计最多八个。相对选择器支持对这些属性取反。表单约束验证仍需单独实现。

嵌套规则开头的 `:is()`、`:where()` 可包含显式父引用和独立祖先路径。相邻或后续同级来源支持单独否定首尾位置，或否定一个类名与首尾位置组成的条件。子元素和同类型位置按挂载顺序计算。

### 用自定义属性绑定布局数值

Rust 视图可用对象形式的 `:style="{ '--level': level }"` 绑定未注册的自定义属性。后代可以用 `padding-inline-start: calc(var(--level, 1) * 24px)` 设置缩进。每个列表实例读取自己的值。别名在声明处解析，后代覆盖同名属性不会改变继承的别名。

绑定值限有限数、px 长度和百分比。空串移除绑定，非法值不会触发 `var()` 的缺省值。尺寸、内外边距、定位偏移、间隔和 Flex 数值支持 `calc()`、`min()`、`max()` 和 `clamp()`。加减和比较要求单位一致，乘法至少有一个纯数，除数须为非零纯数。动态混合百分比和像素、颜色、任意声明文本及已注册属性不属于该绑定范围。RVUI v12 需要重新生成匹配的视图和宿主。

### 标量自定义属性注册

外部和内嵌样式支持 @property 注册。syntax 使用带引号的单一类型 `<number>`、`<percentage>` 或 `<angle>`，initial-value 为同类型字面量，inherits 显式指定布尔值。注册先于级联生效。计算值类型错误时先继承或恢复注册初值，再供其他变量读取。角度统一为度。其他语法和需要计算的初值保留诊断。注册本身不提供动画轨道、渐变或遮罩。

computed.py 以复选框切换继承百分比和非继承数值，覆盖显式继承及取消勾选后的恢复。外部间距声明遇到缺失变量或空替换时复位相应轴并保留诊断。

### CSS 作用域边界

支持 `@scope (.root) to (.limit)`，每个边界使用一个复合选择器。单个父选择器的样式规则内支持 `@scope (&)`。终止边界排除自身及后代，内部可重新匹配新的根。使用 `:scope` 匹配根。来源、重要性、级联层和选择器权重相同时，优先采用距离最近的生效根，再比较源码顺序。组件自身的 scoped 样式边界独立保留。

computed.py 覆盖随勾选变化的根、:where() 内的直接子项、接近度、边界排除和回退。暂不覆盖任意作用域块嵌套、边界列表、隐式根、作用域关键帧或注册。悬停媒体条件只在每个选择器分支都要求正向悬停状态时复用已有事件证据，通用设备能力查询仍依赖宿主。

### 展开状态

原生单选 select 的 `:open` 使用弹出列表的实际状态。普通按钮仅设置 aria-expanded 时不会命中。open_state.py 在两种 Rust 宿主中核对键盘和鼠标展开、Escape、选项提交、无障碍展开状态及精确尺寸。浏览器顶层弹出和选择器内部部件仍有独立限制。

### 折叠状态

details 以 summary 作为首个元素，正文放在独立子元素内。静态 open 表示初始展开。每个实例独立保存布尔状态，折叠时保留已挂载正文。Enter、空格和指针激活同步改变原生展开语义、CSS :open 和 [open]。折叠内容退出 Tab 顺序。宿主保留原始标签名称。

disclosure.py 核对两个独立折叠区的键盘和鼠标操作、焦点顺序及精确尺寸。暂不支持同名组、循环行、自定义 summary 点击事件以及直接正文子项自身的可见性绑定。未绘制默认三角标记。

### 基础约束选择器

`:required` 和 `:optional` 使用 HTML 必填状态。`:valid` 和 `:invalid` 按实际投影值检查必填文本是否为空、单个 ASCII 邮箱格式及必选复选框。禁用和只读编辑器均不命中有效或无效状态。ARIA 必填与无效标记独立提供无障碍语义。constraints.py 使用 Chrome 和两种 Rust 执行路径对照输入、勾选和清空后的控件尺寸及 :has() 祖先联动。

暂不覆盖用户交互后才触发的有效性、整表提交拦截、自定义约束、URL 语法、单选组和 select 有效性。识别选择器不代表这些控件已有相应校验。

### 软件渐变图层

矩形面板支持最多 15 张渐变图像，任意位置可有 none 空层。background 简写仅末层可指定底色，可放在图像前后。清除 background-image 保留底色，background 简写省略底色时重置。双位置色标按两个色标计算，位置必须严格递增。透明色标会透出底色。单图像 mask-image 或 mask 对整个子树应用透明度。圆形、像素距离、双停点遮罩继续使用现有原生路径。新增图层依赖软件渲染器，GPU 路径尚不支持。

- 中心位置使用两个百分比或 center。椭圆半径使用两个正百分比或 farthest-corner。圆锥渐变从正上方顺时针计算。Ruvis 使用归一化轴，因此只接受明确且相等的宽高，运行时调整也需保持正方形。
- 支持 2～256 个色标，位置为 0%～100%，圆锥渐变也支持角度。省略的位置按相邻端点插值。暂不支持重复渐变、非递增或重合硬色标、带圆角或外阴影的图层背景，保留诊断。
- layers.py 对照 Chrome 在移除前、移除后、恢复后三个阶段的三块 96 × 96 区域。两宿主整帧必须一致，渐变区域单通道偏差最多 1，移除后须逐像素一致。传入 --strict 可要求三块区域全部 RGB 零差。

### 绘制属性的计算值失效

外部样式的获胜声明引用缺失或循环变量，或替换后变为空值时，保留诊断并重置对应分量。范围包括已支持的边框简写、宽度、样式、颜色、物理和逻辑圆角以及面板阴影。严格样式仍报错。矩形 div 的整盒渐变背景简写可使用 scroll 和一至两个相邻的 repeat 或 no-repeat，省略图像或颜色会重置对应层。尚不支持指定图像尺寸后的平铺及 fixed、local 附着模式。

## 指针命中

渲染器声明 `pointer-events=1` 时，HTML 盒继承 `pointer-events`。父级设为 `none` 时，子级可用 `auto` 恢复命中。该属性保持键盘聚焦和布局不变。支持全局关键字 `inherit`、`initial`、`unset`。暂不支持 SVG 命中区域。

[命中测试](../tools/css-compat/pointer_events.py) 在复选框切换级联前后，以 Chrome 为基准检查坐标点击和 Tab 导航。通过 `RUVIS_PATH` 指定具备该能力的渲染器，分别运行默认 Rust 模型和 `--script` 脚本模型。

## 分段文字与段落

检测到 `run-styles` 后，嵌套 span 支持字体栈、纯色背景、下划线、上划线和删除线。`run-typography` 进一步支持逐段字距、OpenType 特性和可变轴。空绑定在样式表中保留对应位置，字形和可用轴取决于实际字体。

`paragraph-style` 支持 word-spacing 长度、word-break（normal、break-all、keep-all）、overflow-wrap 和 word-wrap（normal、anywhere、break-word）、line-break（auto、normal、loose、strict、anywhere）。white-space 仍决定是否允许软换行。允许换行时，文字默认采用 `overflow-wrap: normal`，没有断行机会的长词会溢出行框。line-break 的 auto 使用 normal 的断行强度。
当 `div` 内只有一个非空 `span`，且两侧只有可折叠的空白时，该 `span` 保留自己的文字布局节点，可独立设置 `line-height`。例如父级行高为 18px，唯一的 `span` 可设置为 24px。与其他文本片段混排时仍共享段落，暂不支持在同一行内为各片段分别设置行高。

`text-language` 将继承的语言传给文字整形。`inline-direction` 与 `inline-context` 同时存在时，由原子行内盒组成的块容器可按 RTL 排序。具备 `inline-bidi` 时，原子子项可结合 LTR 或 RTL 使用 isolate、bidi-override 和 isolate-override。排序只作用于盒之间，不反转单个文字叶内部的字形，也不覆盖文字与独立控件混排。具备 `run-paragraphs` 和 `paragraph-style` 时，嵌套 span 可指定词距及断行规则。逐段 lang 还需要 `text-language`。无法映射的写法保留诊断。

运行 `tools/css-compat/inline_bidi.py` 和 `tools/css-compat/run_paragraphs.py`，传入 CLI 路径和 `--browser PATH`，即可将两种 Rust 宿主与 Chrome 对照。前者验证 RGB，后者验证实际占用行数。前者加 `--adjacent` 可复测相邻复选框焦点框的影响。

IR 35 需要重新生成视图并重建宿主。执行 `python tools/css-compat/text_editor.py target/debug/ruvue.exe target/text --exercise` 验证两种 Rust 宿主。测试扩展能力时设置 RUVIS_PATH 并追加 `--modern`。
