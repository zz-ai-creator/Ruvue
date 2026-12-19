# RV-Explorer M2.2 的脚本与运行时复核

应用记录见 RV-Explorer 的 `docs/m2-review.md`、`docs/v4-gaps.md` 与 `dist/M2.2-benchmark.csv`。应用基线为 Ruvue a079ce5、Ruvis 35a8ef4。以下核对基于 Ruvue 9bc2145 的标签与样式实现。只登记问题，不修改示例和验收标准。

[编译器复核](m22-compiler-review.zh-CN.md) 记录外部 Rust 列声明、字段诊断、按 key 更新和统计口径。两份记录中的 M2.2 均指 RV-Explorer 的应用里程碑。

## 已复现

- 在 `<window>` 下放 `<div @dblclick="open">Open</div>`，Rust 脚本声明 `fn open(s: &mut State)`，`ruvue check App.rv --json` 返回 RV9001，改为 button 仍报未声明事件。`emit/live.rs` 单独识别 drawing 的双击。`emit/script_tools.inc` 的 Gesture 监听能返回 double、context、drag、dragEnd 和 cancel，限命中监听节点，不能把普通 div 上的监听当成新增命中目标。应用的 500ms 再激活判定与原生双击不同。
- `<div class="x" />` 配 `.x {border-bottom:1px solid red;}`。内嵌 `<style>` 块在 check 返回 RV9001，改为本地 `<style src="./border89.css"></style>` 后 ok=true、diagnostics 为空，stderr 有 skipped declaration。仅检查 JSON 会漏掉跳过项。编译器侧另测同一声明经内嵌样式块的 `@import` 引入时返回 RV9001。复测时同时保存退出码、JSON、stderr、实际几何与局部截图。自有样式可按属性表分别验证宽度和颜色，第三方原文保持不变。
- 编译器侧的最小 Rust 样例中，`role="button"` 的动态名称初值为空，`check` 成功，`tree` 挂载返回 RV0001。初始化为非空名称后通过。静态空串在该样例中由 `check --ui` 返回 RV9001。复测时保留可访问名称回退、条件挂载和后续清空等独立用例。

## 分工与待验

1. Ruvue 已有 `capabilities --json`、标签契约、[CSS 与标签索引](reference/capabilities.json)、check、tree、test。建议优先补按标签列出事件、条件和支持路径的机器表、警告位置与可选严格模式，同时报告 CLI、生成宿主与实际运行时的版本。统一入口需分别报告静态检查、真实挂载和场景结果。编译器核对可静态确定的空名和绑定位置，动态空名仍需挂载检查。
2. Ruvis `docs/limitations.zh-CN.md` 记录当前双击为同一可交互目标、第二次按下间隔 ≤450ms、两轴分别 ≤4 物理像素，未使用系统偏好。下一步用可交互行与普通容器分别验证冒泡、焦点、Ctrl/Shift、右键、拖放及滚动定位。修饰键、文本选区、滚动范围与原生拖放已有底层路径，多选策略由应用负责。主题变量回退、Flex 高度和底栏溢出需在 125% 下比较客户区、逻辑框和物理裁剪，尚未在本次复现。
3. 1 万空文件、每页最多 96 项，合并 8 轮逐次样本后，应用测得 Release 新页/缓存返回中位数 77.94/16.26ms，体积优化新页 97.11ms。每种构建含 832 次新页和 80 次返回，CSV 仅列分轮摘要。该耗时覆盖点击到首行变化，不能据此定位瓶颈。建议在 [M34.11](m34.zh-CN.md) 用窗口、事务和帧号关联状态、绑定、key 复用、排队、计算、收集、布局、绘制及呈现，脱敏导出。Ruvis `Scene::trace`、`set_render_timing(true)` 和 Stats 已有后半段计时，文字子项避免重复计入。区分 worker 投影复用行数、宿主复用句柄数和布局缓存命中数。复测保持文件集、页序和构建配置，分开报告首访和缓存命中。
