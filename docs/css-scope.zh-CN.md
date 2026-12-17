# 面向 Ruvis 的 CSS Lite 范围

[English](css-scope.md) · 简体中文

Ruvue 的 Ruvis 后端已实现 P0、P1。P2 尚在规划中。

## 基础语法

领域 | 已接受子集 | 边界
---|---|---
Selectors / 选择器 | `.class`, `class="a b"`, `:class="{ dark: dark }"` | 后匹配的声明按样式表顺序覆盖，不支持组合选择器。
Variables / 变量 | `--name`, `var(--name)` | 向下继承，仅替换完整值。
Sizing / 尺寸 | `width`, `height`, `min/max-width`, `min/max-height` | 仅非根节点。逻辑像素、0、百分比、auto。窗口尺寸用属性设置。
Spacing / 间距 | `padding`, `margin`, `gap`, `row-gap`, `column-gap` | 非负像素、0 或百分比。内外边距有四边长属性。gap 支持单值或双值。
Placement / 定位 | `position: relative/absolute`, `top/right/bottom/left`, `aspect-ratio` | 物理方向偏移。
Flex | `display: flex`, `flex-direction`, `flex-wrap`, `flex-grow`, `flex-shrink`, `flex-basis` | 默认横排。
Alignment / 对齐 | `align-items`, `align-self`, `align-content`, `justify-content` | 支持 start、end、center、stretch、flex-start、flex-end。内容对齐另支持 space-between、space-around、space-evenly。
Grid | `grid-template-columns/rows`, `grid-auto-flow`, `grid-row/column` | 显式轨道支持 px、%、auto、fr、简单 minmax()。正数网格线、跨度、行或列流。
Paint / 绘制 | `background`, `background-color`, `border-radius` | 面板纯色 #RGB 或 #RRGGBB。统一或独立像素圆角，不代表裁剪子节点。
Text / 文本 | `color`, `font-size`, `font-weight` | 继承 RGB、像素字号和 1–1000 整数字重。
Motion / 动效 | `transition: background-color 160ms` | 单一面板背景色过渡，正整数毫秒。

## P0 · 布局与绑定

[样式示例](../crates/ruvue-backend-ruvis/examples/Styles.ruvue) 需要 Ruvis 的 `native-style` 第 1 版。CSS 在启动前完成编译。运行时根据父节点样式、动态类开关、控件状态和系统外观选择预编译结果。

- `gap` 双值按行、列排列。`inset`、`margin`、`padding` 按 CSS 顺序支持一至四值。负像素和负百分比仅适用于外边距与偏移。后写的长属性覆盖已展开的简写。
- `flex` 支持 `none`、`auto` 或完整三元组。网格支持 `justify-items`、`justify-self` 和 `repeat(n, track)`，每次重复一条轨道，每轴展开上限 256 条。
- `display: none` 隐藏非根子树并保留实例状态。`v-if` 移除实例。`overflow: hidden` 启用裁剪，`overflow-y: auto` 启用垂直滚动。Ruvis 默认按祖先边界裁剪子节点。
- `:style="{ width: progress }"` 的键固定，支持宽高及其最小最大值、四向偏移、统一内外边距、统一间距及 flex 三个长属性。绑定标量字段或行字段，带连字符的键用单引号。长度接受逻辑像素数值或带 px、% 的字符串。伸缩系数无单位。空字符串恢复类样式。非法运行时值会在场景更新前报错。绘制与文本样式通过动态类切换。

## P1 · 绘制、文本与交互

- 透明色使用 `transparent` 或 `#RRGGBBAA`。面板支持 `border: 1px solid #abc`、`border-color`、从左上角顺时针排列的一至四个圆角值、各角独立长属性和单层外阴影 `box-shadow: x y blur [spread] color`。长度使用 px，`none` 清除阴影。
- 文本继承逗号分隔的 `font-family`、正像素 `line-height`、`text-align`（left、center、right）和 `white-space`（normal、nowrap）。单行 Text 可设置 `text-overflow: ellipsis`。折行与省略互斥。
- 控件类名后可跟一个 `:hover`、`:active`、`:focus-visible` 或 `:disabled`。通过 `disabled="true"` 或 `:disabled="locked"` 禁用。状态规则优先于普通类，同级按源码顺序。绑定样式最后应用。
- `color-scheme: system` 跟随桌面外观，子树可以用 `light` 或 `dark` 覆盖。背景色、前景色与边框颜色可用 `light-dark(#fff, #123)` 选择两个字面颜色。整值 `var(--name, fallback)` 支持继承与局部覆盖，引用变量环时报错。

```sh
ruvue preview crates/ruvue-backend-ruvis/examples/Styles.ruvue --backend ruvis
ruvue test crates/ruvue-backend-ruvis/examples/Styles.ruvue --backend ruvis --scenario crates/ruvue-backend-ruvis/examples/styles.json --json
```

## P2 · 合成与响应式布局

评估分组合成 `opacity`、线性渐变、`z-index`、平移、缩放、旋转、颜色与透明度及变换过渡、视口单位和窗口宽度断点。绘制层级与逆变换命中必须一致。暂缓浏览器文档流、浮动、任意选择器、外链样式表、无限制 CSS 函数及关键帧。

## 验收

每项新增能力都要覆盖正反编译用例，在 640 和 840 两种宽度检查 `tree`，在 1× 和 2× 对比 `render`，通过 `test` 回放相关交互。动态值比较 QuickJS 和 V8 的最终状态。明确诊断不支持的组合。M9-9 验收包含 P0 和 P1。
