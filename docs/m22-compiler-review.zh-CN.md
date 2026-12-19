# RV-Explorer M2.2 编译器开发体验核查

本轮只记录证据和取舍。应用基线为 Ruvue a079ce5、Ruvis 35a8ef4。以下最小复现实测使用 Windows 上独立检出的 Ruvue 9bc2145，运行 `cargo build --locked -p ruvue-cli` 后使用本次生成的 CLI。应用侧材料为 RV-Explorer 的 docs/m2-review.md、docs/v4-gaps.md、apps/rv-explorer/src/BrowserSurface.rv 及 crates/rv-explorer-core/src/display.rs。未将相邻工作树的未提交框架变更计入能力。

## 已复现的字段发现边界

BrowserSurface.rv 已复用 explorer::Session。它另声明 11 个字段的 Row 和 3 个字段的 Place，分别从 explorer::Row 和 explorer::Link 转换。init 中首次 render_view 先生成投影，随后由视图转发动作。daisyUI 与 Fluent UI 可以共享会话和数据语义，第二套宿主的实际复用尚待验证。

在独立 Cargo 包中将 explorer 指向 rv-explorer-core，Rust 库中 `pub fn probe(_: explorer::Row) {}` 通过 cargo check。将以下 App.rv 作为 package.metadata.ruvue.entry，执行 `ruvue check --manifest-path Cargo.toml --ui --json`。

~~~html
<script lang="rust">
#[derive(Default)]
struct State { rows: Vec<explorer::Row> }
</script>
<template><window><div v-for="r in rows" :key="r.id">{{ r.name }}</div></window></template>
~~~

- 限定路径得到 RV9001，报告 Unknown Rust view field or getter rows，定位到循环所在元素。换成本脚本声明的 `struct Row { id: String, name: String }` 和 `Vec<Row>` 后通过。再把 r.name 改成 r.nam，诊断能指到插值表达式。
- [list_columns](../crates/ruvue-compiler/src/rust.rs#L753) 按脚本声明表解析简单标识符，递归和不支持的列有边界。[row_bindings](../crates/ruvue-backend-ruvis/src/emit/development.rs#L987) 已按列生成访问桥。外部脚本文件、外部业务对象和跨 crate 自动发现列是三个不同能力。
- 手写转换已有 Rust 类型检查，字段删除、类型不兼容通常能暴露。源类型新增字段可能被忽略，同型字段误接也可能通过。仅靠同名字段比较不能验证语义。

### 建议决策与归属

1. 编译器先改发现失败的定位。保留 State.rows 类型路径、声明跨度、模板使用点和失败原因，提示本地投影或 getter。跨文件附原文件与相关位置。能解析出列表但列缺失时给出可选列。避免把未解析的外部类型误报成缺少 State 字段。
2. 在第二个 UI 宿主接入前，由应用与编译器试验一份显式、只读的列声明，描述外部类型路径、公开列名、类型、别名和稳定 key。先生成共享列目录与 Rust 访问代码，复用现有绑定计划。让 rustc 检查可见性和准确类型。快速 UI 检查只消费已声明的目录，明确标记尚未经过 Cargo 核验的项。避免扫描整个依赖源码猜测宏展开、重导出、cfg 或私有字段。
3. 默认允许未投影的业务字段，严格覆盖模式仅用于显式导出的视图模型。禁止自动开放写入，写回通过现有动作或明确授权的列。模板编辑不应改变 Rust 接口，列契约变化应使缓存失效。是否采用 derive 导出、如何传递版本化目录及支持泛型，待两套宿主证明需要后再定。
4. 复测同一 Row 和 Link 目录供两种皮肤使用，检查新增、删除、改名、类型变化、同型字段互换、重复别名、私有列和条件编译。使用不同哨兵值断言 name、path 等实际输出。模板与 CSS 编辑应保持零编译，列变化要重新核验。此方案尚未实现。

## 已复现的检查与挂载差异

将下例保存为 Name.rv，执行 `ruvue check Name.rv --json` 和 `ruvue tree Name.rv --json`。派生样例分别执行 `ruvue check Name.rv --ui --json`，同时收集 stderr。

~~~html
<script lang="rust">
#[derive(Default)]
struct State { name: String }
impl State { fn open(&mut self) {} }
</script>
<template><window><div role="button" tabindex="0" :aria-label="name" @click="open"></div></window></template>
~~~

|独立改动|9bc2145 实测|建议|
|---|---|---|
|原例及非空对照|check 通过，tree 返回 RV0001 和 Expected a mounted accessible name or an aria-label fallback。增加 `fn init() -> State { State { name: "Open".into() } }` 后 tree 通过|应用首帧准备投影。运行时在语义解析后附组件、节点和绑定位置。动态空值、异步清空、列表换页及条件挂载用场景复测|
|把动态属性替换为 `aria-label=""`|RV9001，定位到元素，提示交互角色需要点击和名称|只在能证明没有有效名称来源时静态拒绝。区分缺失、常量空串和动态值，考虑引用、内容与角色回退，避免执行用户 init 推断值|
|仅将 click 改成 dblclick|先触发交互角色要求 click 的诊断|保留 click 和键盘路径再验证事件能力|
|保留 click，另加 `@dblclick="open"`|RV9001，Undeclared component event dblclick，定位到该事件|把原生标签不支持的事件与自定义组件未声明事件分开，附可用事件及限制|
|追加 `<style src="./test.css"></style>`，文件内容为 `div { border-bottom: 1px solid red; }`|退出 0，JSON diagnostics 为空，stderr 在 test.css 字节 6 警告 skipped declaration|将跳过项同步进结构化警告，保留文件、字节、行列、原声明和原因。给出经验证的分项写法，不静默改写层叠|
|同一声明放入内嵌 style 块或由该块 @import|两者均返回 RV9001，导入路径能指向 CSS 文件|按样式来源分别回归，明确兼容与严格路径，不能把所有简写归为静默跳过|

[样式处理](../crates/ruvue-backend-ruvis/src/style.rs#L1458) 有回滚和去重警告路径。[名称解析](../crates/ruvue-backend-ruvis/src/emit/runtime.inc#L662) 在挂载时组合多种来源。编译器负责静态来源和模板位置，Ruvue 宿主负责将动态节点与位置关联。建议调试映射按组件、模板节点、绑定槽及文档版本索引，热更新提交时同步切换，回滚时恢复旧映射。发布产物默认不写本机绝对路径。用中文、多字节字符、外部 CSS、嵌套组件和热更新失败逐一核对位置。

`capabilities --json` 已在 elementContracts.div.attributes 列出 @click、@keydown 等，没有 @dblclick。[drawing](../apps/cli/src/elements.rs#L215) 有专用 dblclick，场景 doubleClick 也不证明 div 有此监听。建议 Ruvue 从同一契约生成按标签、角色、脚本类型、修饰符与载荷划分的表，并用正反例验证真实路由。Ruvis 侧 docs/limitations.zh-CN.md「桌面诊断与输入边界」确认同一可命中交互目标第二次 Down 在 450 ms 内且每轴偏移不超过 4 物理像素时产生 Gesture::Double，未读取系统偏好。脚本 Gesture 监听可在命中路径接收 double，普通 div 的冒泡监听不保证命中。应用的 500 ms 同行再次激活有不同语义。复测应分开检查编译、命中、冒泡和脚本回调，覆盖不同目标及阈值两侧。

## 按 key 更新与测量边界

- [NativeProfile](../crates/ruvue-runtime/src/native_view.rs#L9) 已按 worker 批次统计 rows、reusedRows、skippedLists、listDeltas、listSnapshots 和 encodedBytes。[行复用](../crates/ruvue-runtime/src/native_view.rs#L1178) 还检查依赖、生命周期和局部值。[列表传输](../crates/ruvue-runtime/src/native_view/lists.rs#L42) 支持插入、删除、移动和列差异，差量开启且编码更小时采用差量。此处的 JSON 是运行时列表传输，与 RVUI v2 文档分开。
- [宿主协调](../crates/ruvue-backend-ruvis/src/emit/runtime.inc#L1136) 另行处理挂载顺序。投影复用、节点句柄复用、布局缓存命中应分列。热更新 watch 的 reused 也不能代替日常翻页统计。本轮 `cargo test --locked -p ruvue-runtime --test native_transactions` 14 项通过，包括重排、删除重插及拒绝后恢复。[工作台脚本](../tools/check-rust-workbench.py#L73) 已有单行更新 1 行、复用 99 行、差量 1 次的断言，未在本轮重跑工作台。
- 应用按路径生成 id，换页后 key 集合可能完全不同。先测同页单选、同 key 重排、局部交叠、整页更替、缓存返回、重复 key、迟到任务与删除重插。对每次动作记录前后 key 交集数量、生成和复用行数、传输类型与字节、创建和移除句柄数，验证选择、焦点和事件仍指向正确对象。若上游反复生成整表占主导，再评估按 key 提交变更集合，保留版本校验、快照回退与事务回滚。暂不新增第二套差量协议。
- 复核 RV-Explorer 本机 target/perf/results.jsonl 和 stats.py。Windows 1 万空文件、每页最多 96 项，8 轮合并后每种构建 832 次新页和 80 次返回。Release 新页和返回中位约 77.94 与 16.26 ms，Size 新页约 97.11 ms。dist/M2.2-benchmark.csv 与本机 summary.csv 内容一致，只有分轮摘要。直接对分轮 P50 再取中位数会得到 76.88、约 16.00 和约 96.97 ms，不能替代合并样本。此处复算已有记录，未重新跑目录基准。
- 后续单独采样。应用标记点击、任务排队、目录读取、排序与 Session.view。Ruvue 标记投影、差量编码、队列、宿主应用与场景提交。Ruvis 用 Scene::trace、set_render_timing(true) 和 Stats 记录 compute_time、collect_time、layout_time、paint_time、present_time、queued_latency 和 damage。文字布局与绘制为子项，不与包含它们的总时长重复加总。用窗口、动作、请求代次、批次和帧关联，注明合并或丢弃的更新。首行像素改变与提交时间分别报告，导出仅留计数和匿名标识，禁止记录可逆路径 key、文件名或完整状态。

当前点击到首行变化的结果无法定位瓶颈。先完善定位和测量，再决定是否实现外部模型生成或集合更新优化。[脚本与运行时复核](m22-explorer-runtime.zh-CN.md) 记录命令能力、挂载和事件路由。建议在 [M34.11](m34.zh-CN.md) 评估跨阶段计时与脱敏导出，具体排期未定。
