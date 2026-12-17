# Ruvue 样式

[English](css-lite.md) · 简体中文

[面向 Ruvis 的 CSS Lite 范围](css-scope.zh-CN.md)

## Ruvis 样式

[Styles.ruvue](../crates/ruvue-backend-ruvis/examples/Styles.ruvue) 演示动态尺寸、状态选择器、主题继承、文本省略、边框、阴影与滚动。[Layout.ruvue](../crates/ruvue-backend-ruvis/examples/Layout.ruvue) 演示动态类切换。div 默认使用横向 Flex 布局，窗口尺寸用模板属性指定。

## 冻结的 Slint 样式参考

在仓库根目录执行 `cargo run --locked --bin ruvue -- run examples/layouts/LayoutDemo.ruvue`，缩小窗口观察选项换行。[完整示例](../examples/layouts/LayoutDemo.ruvue) 只依赖 Slint 的内建元素和标准控件。

```css
.app { color-scheme: system; min-width: 390px; preferred-width: 600px; }
.options { display: flex; flex-wrap: wrap; gap: 12px 24px; align-items: center; }
.grid { display: grid; padding: 16px; background: var(--palette-control-background); }
.hint { grid-row: 3; grid-column: 1 / span 2; }
```

## 布局选择

在 div 上声明 display。简单 flex 默认横排，column 为竖排，分别生成 HorizontalLayout 和 VerticalLayout。显式 flex-wrap、反向排列、align-items、align-content 或分轴间距会生成 FlexboxLayout。CSS 路径默认不换行。直接使用原生布局标签时保留 Slint 默认值，FlexboxLayout 默认换行。带背景、圆角或边框的 div 在布局外包一层 Rectangle，子项位置和尺寸约束留在外层。

| 写法 | 映射和范围 |
| --- | --- |
| flex-direction | row、column、row-reverse、column-reverse |
| flex-wrap | nowrap 映射到 no-wrap，另支持 wrap 和 wrap-reverse |
| justify-content、align-content | alignment、cross-axis-line-alignment。支持 start、end、center、stretch、space-between、space-around、space-evenly |
| align-items、align-self | cross-axis-alignment、cross-axis-self-alignment。支持 start、end、center、stretch，子项另可用 auto。对齐值也接受 flex-start 和 flex-end |
| order | 横排、竖排或 FlexboxLayout 的直接子项使用整数 layout-order。不要依靠视觉顺序改变键盘导航顺序 |
| gap | 单值为 spacing。双值依次为 row-gap 和 column-gap，对应 spacing-vertical 和 spacing-horizontal，适用于 FlexboxLayout 和 GridLayout |
| padding | 一至四值按 CSS 方位展开，允许 padding-top、padding-right、padding-bottom、padding-left 单独覆盖 |

## 网格和约束

display: grid 生成 GridLayout。建议为每个直接子项明确指定 grid-row 和 grid-column，省略时由 Slint 决定位置。编号从 1 开始，单个数字占一格。2 / 5 和 2 / span 3 均从第 2 格开始占 3 格，原生 row 或 col 为 1。直接写 Slint 属性时保持原生零基编号。当前没有 grid-template-columns、fr、负索引或浏览器自动放置算法。

宽高可用 min-、preferred-、max- 前缀。同轴固定尺寸和尺寸约束不能混用，最小值不能超过最大值。长度用非负 px 或 0，非窗口宽高还可用 100%。horizontal-stretch 和 vertical-stretch 接受非负数，剩余空间由 Slint 按原生约束分配。控件有自己的最小尺寸，窄窗口需同时检查子项和容器。

## 主题

Window 上的 color-scheme 可为 system、light 或 dark。system 或省略时保留平台默认值，另外两项在窗口初始化时设置 Palette.color-scheme。background、color、border-color 可使用 var(--palette-名称)，编译为标准库 Palette 的原生绑定，按需合并导入。

可用名称为 background、foreground、alternate-background、alternate-foreground、control-background、control-foreground、accent-background、accent-foreground、selection-background、selection-foreground 和 border。M1 尚无自定义 CSS 变量、运行时脚本切换或媒体查询。
