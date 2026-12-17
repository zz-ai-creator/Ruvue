# M10-6 · 三方验收记录

[English](m10-acceptance.md) · 简体中文 · [实施计划](m10.zh-CN.md)

本轮优先解决键盘、焦点、指针激活、编辑器和 CSS 共享行为。基准为 Fluent UI React v9.75.0 与 Chrome 159.0.8154.59。验证范围为 Windows 上的软件绘制和浏览器对照。独立 Ruvis 测试、Ruvue 跨引擎测试和组件库试点各有独立结论。

## 覆盖与结果

范围 | 对照及结论
---|---
键盘 | 组件库 Button、Input、Select 共 21 个场景通过。Select 另测 12 条逐键路径和 6 条 Tab 路径。闭合态方向键改变选值，展开时只移动高亮。按基准提交后，先更新模型，再发 change。首次 Tab 或 Shift+Tab 提交关闭并保留焦点，随后恢复遍历。
激活 | 6 条指针路径与基准一致。内部移动 4px、16px 或移出再返回均只激活一次。外部释放不激活。Enter 按下激活，Space 释放激活，期间转移焦点会取消。
编辑器 | 恢复每次实际编辑一次模型事件，验证撤销重做和预编辑。CSS 字体、颜色、方向与内边距映射给编辑器。多语言对照 8 组通过，包含此前失败的 4 组 RTL 输入。
锚定列表 | 组件打开非模态列表时相邻按钮位置保持不变。外部点击会关闭列表、提交待选值，并激活外部按钮一次。再次点击触发器或选中选项后，焦点留在触发器上。QuickJS 和 V8 在两种缩放下均执行 [18 步场景](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/overlay.json)。
输入状态 | [字段回放](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/fields.json) 验证两个方向的 Tab 进入、只读选区与剪贴板行为、解除只读后的编辑、占位文字与颜色，以及输入框和组合框的无效状态语义。
视觉命中 | 普通元素与控件分别验证。CSS 状态沿最上层命中元素及其祖先传播，激活事件仍交给符合交互条件的控件。
字段与弹层 | 回放 8 条编辑器序列、6 条弹层路径、12 条 Select 按键路径和 6 条 Tab 路径。32 组字段墨迹对照覆盖两档缩放、两套主题、三种尺寸和无效态。文字起点和纵向边缘的最大误差为 1 逻辑像素。
CSS | [同源测量](css-parity.zh-CN.md)覆盖 16 组布局、8 组交互和 4 组编辑器墨迹对照。9px 间隙精确匹配，显式焦点和按压样式的抽样颜色一致。
无障碍 | 通过控件语义、可访问值与焦点顺序断言。平台读屏器与真实候选窗另验。

## 复测与边界

按照[共享 CSS 环境说明](css-parity.zh-CN.md)运行 `pwsh -File tools/verify.ps1 -WebParity`。按键和指针用例位于 [key-route](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/)。对照图、差异图和数值报告位于 target/css-parity。组件库单独保留每条参考序列、版本和失败步骤。场景覆盖有交集，不能相加作为独立样本数。

默认焦点环是平台样式。若要求一致的外观，组件必须提供明确、可见的焦点样式。原生系统菜单、字体光栅化、圆角抗锯齿和未测变体不在像素一致性声明内。Windows 三个试点在 1× 和 2× 下均已通过，结论限于固定版本的 Web 用例、支持的交互与预先约定的容差。真实输入法候选窗、系统读屏器、其他平台和默认后端切换仍需在采用前独立验证。

## 试点证据

- 360 × 200 试点覆盖 Button、Input、Select，包含浅深主题与 1×、2× 两档缩放。每个主题和缩放组合检查 11 个状态的填充、顶边与底边纯色。三个控件的盒子边缘均一致。按钮键盘焦点使用 2px 内描边，标签位置不变。Input 和 Select 底线随悬停、按压和焦点变化。
- Tab 进入输入框时全选原有文字。两种缩放下选区底色均精确匹配，白底为 #3367d1，#292929 背景为 #083ca6。切换底色时应保留选区。
- 无效态 Input 前缀曾偏左 10px。复测浅深主题及两档缩放后，前缀起点均一致。独立测量前缀、实际值与后缀墨迹边界，误差均在 1 逻辑像素以内。
- 首次高对比度对照中，2× 禁用 Select 边缘未通过。同一浏览器页面在不同帧的绿色通道出现 169 与 170 两种值。首次失败证据单独保留。连续稳定采集后，30 项高对比度用例按原有纯色精确标准全部通过。试点与高对比度共记录 68 个浏览器状态，每个状态连续 5 帧一致。
- 列表展开脱离文档流。提交、关闭、重复触发和外部点击的事件顺序与基准一致。原生菜单外观由平台控制，对比范围包含行为、焦点、可访问状态和相邻布局。

## 光栅差异

在 1× 下，Select 键盘聚焦和指针按压时，左下角外侧各出现一个部分覆盖的像素。360 × 200 样例中，浏览器在坐标 (15, 142) 的白底上绘制 #e2edf7，在 #292929 背景上绘制 #2d3742，原生保留背景色。按 8 位量化后的三个颜色通道分别计算覆盖率并取交集，两套主题均约为焦点色的 12%。直边与 2px 焦点线主体精确一致，2× 未出现该边缘差异。报告保留原始差异计数。无法归因的外侧像素、纯色差异或超出容差的位置偏差仍会阻止验收。

网格与滚动示例需要 Ruvis `7c8fade` 或更新版本。内描边需要 Scene::set_inset_outline，完整视觉测试还需要选区合成。该提交尚未包含这两项。

## M10-7 复测

- 早期试点通过的范围保持不变。新增的严格整图检查仍有失败。见 [CSS 对照](css-parity.zh-CN.md)。
- 四边颜色、独立轴越界绘制和指针命中的采样结果一致。交界处仍存在 1 级蓝通道差异。显式圆角裁剪会限制双轴。
- 混排的两个 H 在 1× 和 2× 的墨迹底边分别为 35 和 70（半开区间）。字形栅格仍有 203 和 399 个像素不同。独立的 100×60 面板，圆角半径 12px，在两档缩放下分别有 76 和 160 个像素不同。
- 浮动盒子可参与块布局。逐行文字绕排需要每行的可用区间，当前文字测量仅获得一个矩形。系统菜单像素、真实输入法和读屏器仍需独立验证。
- 表单关联需要 Ruvis 的 `set_label_target`，独立边框颜色和溢出需要 `set_border_colors` 和 `set_overflow_visible`。

### DirectWrite 与预乘覆盖复测

Chrome 159 默认 GaneshGL 路径的 14 组参考各有 5 帧稳定图像。启用 DirectWrite 和预乘覆盖后，Baseline 和 Rounded 的 1×、2× 整图 RGB 差异均降至 0。Edges 仍为 1 / 2 个像素，FloatText 降至 3451 / 11684 个像素，首个差异出现在物理行 45 / 89。整图验收仍未通过。此前软件诊断数据仅适用于当时的原生版本。

行段接入后，[FloatText](../crates/ruvue-backend-ruvis/tests/fixtures/parity/FloatText.ruvue) 的文字盒为 200×100，起点为 (0, 0)。1× 和 2× 各 5 帧均与 Chrome 整图一致，Rounded 与 Baseline 也保持零差异。Edges 的四种状态仍各有 1 / 2 个像素不同。

Ruvis `a72852e` 支持标签转焦、独立轴溢出和四边颜色，能够构建 Checked 和 FloatText 示例。复现上述完整结果还需要后续的 Switch 键盘处理、Windows DirectWrite、圆角覆盖和浮动文字行段实现。

### 分组控件和文字布局

使用具备 `set_tab_stop`、`layout_bounds`、`CheckboxMixed`、`RadioGroup`、`TabList`、`Tab` 和 `ProgressBar` 的 Ruvis 版本。在仓库根目录运行以下命令。

```sh
cargo test --locked -p ruvue-cli --no-default-features --test ruvis web_keyboard_and_pointer_routes -- --ignored
```

[上下文场景](../crates/ruvue-backend-ruvis/tests/fixtures/context/context.json) 检查注册与清理、最近祖先覆盖及带键复用。[分组场景](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/groups.json) 检查顺序入口、焦点与选中状态、禁用项、混合态和进度数值。两组均在 QuickJS 和 V8 下覆盖 1× 和 2×。

[文本行](../crates/ruvue-backend-ruvis/tests/fixtures/parity/InlineWidths.ruvue) 两档缩放共八个逻辑框与 Chrome 一致，每档五帧参考稳定。末端右缘为 138.796875 CSS px。绘制边界依旧对齐设备像素。

### 菜单和展开收起验收

使用支持独立锚定弹层、保留输入方式的转焦、无障碍关系、多层阴影、虚拟时钟和可反转高度过渡的 Ruvis。运行上述键盘路由测试。主题验收可使用 `ruvue test <entry> --backend ruvis --scenario <file> --engine quickjs --theme light --scale 1 --json`，并覆盖 V8、深色和 2× 的组合。

| 入口 | 场景 | 验证内容 |
|---|---|---|
| [菜单](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Menu.ruvue) | [menu.json](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/menu.json) | 触发状态、挂载关系、独立宽度、零间距、键鼠焦点、禁用命令、可勾选项、退出和恢复 |
| [数组模型](../crates/ruvue-backend-ruvis/tests/fixtures/array-model/App.ruvue) | [arrays.json](../crates/ruvue-backend-ruvis/tests/fixtures/array-model/arrays.json) | 父子写入、具名模型、缺省值、默认值、有序事件快照 |
| [展开收起](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Disclosure.ruvue) | [disclosure.json](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/disclosure.json) | 固有高度、中间尺寸、反转、焦点、动态内容与延迟启动 |

对照 React 时分别保留菜单表面与阴影采样、按钮文字边界、状态变化和事件顺序。单选和多选手风琴均检查启用和禁用标题。交互通过不能消除图像差异。

展开场景使用 `cubic-bezier(0.8,0,0.2,1)` 收起起点 y = 32、高度 120px 的面板。在 50 和 150 ms 时，后续控件的逻辑 y 坐标约为 146.28 和 37.72。无变换的绘制边界在设备缩放前取整为 146 和 38 逻辑像素。场景以零容差检查这两条绘制边界。

### 窗口边界的焦点

用键盘打开菜单，在首项按 Shift+Tab。弹层关闭，从触发器开始逆序遍历。触发器前有按钮时，焦点回到该按钮。触发器是首个顺序停靠点时，原生窗口回绕到最后一个停靠点，Chrome 则将焦点移出文档。浏览器对照中单独记录该场景，保留原始断言。实际窗口焦点仍需在各目标平台配合辅助技术验证。

### 组件组合与字段关系

以 `crates/ruvue-backend-ruvis/tests/fixtures` 为起点，使用上面的 `ruvue test` 命令分别验证 QuickJS 与 V8、浅色与深色、1× 与 2×。入口和场景位于同一目录。

| 入口 | 场景 | 核验内容 |
|---|---|---|
| [受控模型](../crates/ruvue-backend-ruvis/tests/fixtures/controlled/App.ruvue) | `states.json` | 接受和拒绝更新、本地状态、表单编辑、属性与事件顺序 |
| [嵌套菜单](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Submenu.ruvue) | `submenu.json` | 锚点、逐层返回、整链退出、焦点与关闭顺序 |
| [字段](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/FieldRefs.ruvue) | `field-refs.json` | 名称、描述顺序、卸载、必填与无效状态 |

子菜单的触发项声明 `aria-haspopup="menu"`，同层紧跟 `dialog popover="auto"`。左右键按文本方向解释，侧向布局优先向右并在视口边缘翻转。脚本主动关闭父级时应一并清空嵌套模型。通过原生 Tab 和外点关闭时，关闭事件从内向外发送。另行核对组件库自定义图标的着色范围、父级拒绝更新后的勾选状态和事件参数。语义树不能替代真实读屏器验证。

焦点和绘制在同一帧验收。打开子菜单后不移动鼠标，不推进时钟，立即断言子项获得焦点样式、父项恢复普通样式。对照菜单时，在明暗主题与两档缩放下分别两次打开子菜单，采集父项与首个子项的外侧、边缘和填充色。双引擎合计 96 个采样点精确一致。整图仍有差异，采样结果不能代替整图断言。
