# 面向 Ruvis 的 CSS Lite 范围

[English](css-scope.md) · 简体中文

Ruvue 的 Ruvis 后端已实现下列 P0 至 P2 子集。

## 基础语法

领域 | 已接受子集 | 边界
---|---|---
Selectors / 选择器 | `.class`, `class="a b"`, `:class="{ dark: dark }"` | 后匹配的声明按样式表顺序覆盖，不支持组合选择器。
Variables / 变量 | `--name`, `var(--name)` | 向下继承，支持嵌套引用与回退。
Sizing / 尺寸 | `width`, `height`, `min/max-width`, `min/max-height` | 仅非根节点。逻辑像素、0、百分比、auto。窗口尺寸用属性设置。
Spacing / 间距 | `padding`, `margin`, `gap`, `row-gap`, `column-gap` | 非负像素、0 或百分比。内外边距有四边长属性。gap 支持单值或双值。
Placement / 定位 | `position: relative/absolute`, `top/right/bottom/left`, `aspect-ratio` | 物理方向偏移。
Flex | `display: flex`, `flex-direction`, `flex-wrap`, `flex-grow`, `flex-shrink`, `flex-basis` | 默认横排。
Alignment / 对齐 | `align-items`, `align-self`, `align-content`, `justify-content` | 支持 start、end、center、stretch、flex-start、flex-end。内容对齐另支持 space-between、space-around、space-evenly。
Grid | `grid-template-columns/rows`, `grid-auto-flow`, `grid-row/column` | 显式轨道支持 px、%、auto、fr、简单 minmax()。正数网格线、跨度、行或列流。
Paint / 绘制 | `background`, `background-color`, `border-radius` | 支持十六进制、命名色、rgb() 和 rgba()。统一或独立像素圆角，不代表裁剪子节点。
Text / 文本 | `color`, `font-size`, `font-weight` | 继承 RGB、像素字号和 1–1000 整数字重。
Motion / 动效 | `transition: background-color 160ms` | 支持逗号分隔的过渡列表，时长用 ms 或 s。

## P0 · 布局与绑定

[样式示例](../crates/ruvue-backend-ruvis/examples/Styles.ruvue) 需要 Ruvis 的 `native-style` 第 1 版。CSS 在启动前完成编译。运行时根据父节点样式、动态类开关、控件状态和系统外观选择预编译结果。

- `gap` 双值按行、列排列。`inset`、`margin`、`padding` 按 CSS 顺序支持一至四值。负像素和负百分比仅适用于外边距与偏移。后写的长属性覆盖已展开的简写。
- `flex` 支持 `none`、`initial`、`auto` 和一至三个分量。网格支持 `justify-items`、`justify-self` 和 `repeat(n, track)`，每次重复一条轨道，每轴展开上限 256 条。
- `display: none` 隐藏非根子树并保留实例状态。`v-if` 移除实例。`overflow: hidden` 启用裁剪，`overflow-y: auto` 启用垂直滚动。Ruvis 默认按祖先边界裁剪子节点。

### 动态类与内联样式

- `:class="['meter', { active }]"` 支持字符串字面量、对象简写、数组和两个分支的类名均可静态确定的条件表达式。类名必须在作用域样式表中声明。样式表顺序决定规则优先级。
- `:style="[{ width: '80px', flexGrow: 0 }, { width: n + 'px', backgroundColor: tint }]"` 接受静态键对象、简写和数组。后一个对象覆盖同名键。单个对象内重复键报错。可用 `flexGrow` 或带引号的 `'flex-grow'`。样式表仍写连字符名。空字符串或表达式结果为 null 时恢复样式表值。
- 支持宽高及其最小最大值、四向偏移、统一 padding、margin、gap、flex 三个分量，以及面板背景和可继承的文字颜色。颜色使用 #RGB、#RRGGBB、#RRGGBBAA 或 transparent。
- 长度优先用显式 px 或百分数字符串。已有动态数值仍按逻辑像素处理，迁移时先把长度改为带单位的表达式。flex-grow 和 flex-shrink 保持无单位数值。静态样式表非零长度必须有单位。

## P1 · 绘制、文本与交互

- 透明色使用 `transparent` 或 `#RRGGBBAA`。面板支持 `border: 1px solid #abc`、`border-color`、从左上角顺时针排列的一至四个圆角值、各角独立长属性和单层外阴影 `box-shadow: x y blur [spread] color`。长度使用 px，`none` 清除阴影。
- 文本继承逗号分隔的 `font-family`、正像素 `line-height`、`text-align`（left、center、right）和 `white-space`（normal、nowrap）。单行 Text 可设置 `text-overflow: ellipsis`。折行与省略互斥。
- 控件类名后可跟一个 `:hover`、`:active`、`:focus-visible` 或 `:disabled`。通过 `disabled` 或 `:disabled="locked"` 禁用。状态规则优先于普通类，同级按源码顺序。绑定样式最后应用。
- `color-scheme: light dark` 跟随桌面外观，子树可以用 `light` 或 `dark` 覆盖。背景色、前景色与边框颜色可用 `light-dark(#fff, #123)` 选择两个字面颜色。整值 `var(--name, fallback)` 支持继承与局部覆盖，引用变量环时报错。

支持 `light dark` 与 `dark light`，两者在当前有明确明暗偏好的桌面上均跟随系统。`normal` 使用宿主默认外观。`system` 仅作为旧写法保留。

```sh
ruvue preview crates/ruvue-backend-ruvis/examples/Styles.ruvue --backend ruvis
ruvue test crates/ruvue-backend-ruvis/examples/Styles.ruvue --backend ruvis --scenario crates/ruvue-backend-ruvis/examples/styles.json --json
```

## P2 · 合成与响应式布局

[响应式示例](../crates/ruvue-backend-ruvis/examples/Responsive.ruvue) 使用编译期的 [cssparser](https://docs.rs/cssparser/) 读取样式表、规则和声明，[cssparser-color](https://docs.rs/cssparser-color/) 处理颜色。Ruvue 校验支持范围并生成 Ruvis 参数。运行时选择预编译样式，计算尺寸，动态 `:style` 仍限于上文列出的值。

- Window 默认纵向排列，普通 Flex 容器默认横排。`flex: 1` 展开为 `1 1 0%`。默认文本大小为 22 逻辑像素，`rem` 使用根字号，初始基准为 16 像素。自定义属性在声明层解析引用后继承。
- `calc()` 支持同类量加减、标量乘除和括号。宽高、上下限和偏移支持 `vw`、`vh`。百分比与其他长度混算要求可推导父内容尺寸，基于声明值和固定内边距计算，无法跟踪后续 Flex 分配或动态绑定的尺寸变化。
- 支持最多 32 个不同的整数像素断点，如 `@media (min-width: 600px)` 和 `max-width`，包含边界，不嵌套。
- 支持分组 `opacity`、兄弟间整数 `z-index`、水平或垂直双色 `linear-gradient()`。变换按 `translateX(8px) rotate(5deg) scale(0.9)` 顺序书写，各项可省略。平移也可用 translate 或 translateY。以中心为原点，命中采用逆变换。
- `transition` 支持面板背景色、Text 文字色（均为不透明 RGB）、透明度和变换。暂不支持关键帧、外链样式表或浏览器文档流。

## 验收

每项新增能力都要覆盖正反编译用例，在 640 和 840 两种宽度检查 `tree`，在 1× 和 2× 对比 `render`，通过 `test` 回放相关交互。动态值比较 QuickJS 和 V8 的最终状态。明确诊断不支持的组合。
