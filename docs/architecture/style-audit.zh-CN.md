# 模板属性响应式、样式类型与精准 HMR 计划

初始审计基于 Ruvue 002cf5f6 和 Ruvis 8d56202。本次按 Ruvue b5568d2b 和 [WR0–WR8](webref-audit.zh-CN.md) 复核。范围限于展示及必要交互。RA3–RA8 的实际边界见文末。RA9–RA10 仍为规划，不授予 API 或模板权限。

当前可用范围以同版本 [能力清单](../reference/capabilities.json)、[Lite 调用契约](../reference/lite.zh-CN.md) 和实际宿主为准。

## RA0 范围与判定

[HTML](https://html.spec.whatwg.org/multipage/dom.html) 的内容属性与反射属性分开。Ruvue 还有 switch、text、drawing、surface 等原生或扩展词，不能把 75 个元素合计当作标准 HTML 标签数。按 [Vue 指令](https://vuejs.org/api/built-in-directives.html) 区分模板语法、组件输入、事件与透传。按 [DOM](https://dom.spec.whatwg.org/)、[CSSOM](https://drafts.csswg.org/cssom/) 和 [Typed OM](https://drafts.css-houdini.org/css-typed-om-1/) 分开标记对象、成员与能力来源。只选取与本框架相关的候选成员，包括属性族占位符，不涵盖上游所有重载、构造器和数学接口。

## RA1 五维矩阵

[机器矩阵](style-matrix.json)由 [离线脚本](../../tools/style_matrix_audit.py) 生成。根目录运行 python tools/style_matrix_audit.py。输入是已提交的 [能力快照](../reference/capabilities.json)、[单声明探针](../reference/css-probes.json) 和 CLI 从共享属性表导出的 propertyRegistry。矩阵只供审计，永远不参与授权。生成代码须遵守 [Lite 契约](api-contract.zh-CN.md)。

- 2172 行元素与属性族组合。static 的 listed 表示 attributes 中出现原名。reactive 的 colon 表示明确列出带冒号形式，共 328 项。syntax 是 361 个事件或指令语法项。其余 1483 项未见对应冒号标记，不等于拒绝。通配符、别名和透传须回查原契约，不把 data-* 展开成无限多个属性。
- Vue 20 行。rustView.directives 列出 10 项，顶层仅 6 项，差额为 v-else、v-else-if、v-text、v-slot。两层范围要分别查。另 5 项模板机制为受限子集，5 项上游指令无清单证据。静态对象键、类条件上限 8、组件声明优先及根属性透传见 rustView 和 [语言规范](../language.zh-CN.md)。
- CSS 524 行（含此前未枚举的 22 个解析器前缀拼写）为属性名及自定义属性族并集。refs 的 frozen 和 examples 分别指向 probes 与 cssProbes 的零基下标，保留全部 496 和 167 条样本。冻结探针 233 条部分接受、248 条拒绝、15 条重置拒绝。不可将一条声明的解析结果提升为所有值可绘制。cursor、flex-direction、flex-flow、flex-wrap、user-select 有多种观察结果，需按标签和值查证。
- reactive 的 key 是 33 个发射键加 background-color 规范化入口，不能推断任意单位和标签。variableTarget 是 23 个变量计算目标，与直接绑定各自判定。custom-subset 仅涵盖受限数值、px、百分比及指定数学表达式。class 和 style 根绑定也受控件及视口限制。
- web 的 snapshot 仅表示 Rust 原生 StyleSnapshot 中存在宽高、透明度、层级等字段。DOM 14、CSSOM 19、Typed OM 30 项候选均未在快照的 web 精确成员列表中命中。not-listed 不否认已有原生方法。references/dom.rs 中有 get_attribute、class_list、class_name，DomTokenList 只读。references.rs 的 computed_style 返回可空快照。effects.rs 有原生动画入口。不得由此推导出可写 CSSOM 或 Typed OM。
- animation 分列 animations 和 transitions，两表各 24 个名称。hmr 的 slot-candidate 是 17 个可能降低到边距、间距、最小尺寸或纯色槽的名称，不保证能用快速路径。inline-subset 仅指匿名单层全段包装的 class。其余可能通过结构差量或快照更新。? 为证据不足，- 为本行未建模。所有观察均不等于运行验收通过。

|属性|静态|响应式|Web 或原生读取|动画|局部热更新|
|---|---|---|---|---|---|
|width|查探针值|长度及变量|原生快照|列出|未确认专用槽|
|min-width|查探针值|长度及变量|未列|未列|限定已有像素值|
|padding|查探针值|统一值、分边或变量|未列|列出|仅已降低的边|
|opacity|查探针值|0 至 1 或 0% 至 100%|原生快照|列出|未确认|
|max-height|查探针值|有键|未列|源码有处理，清单未列|未确认|
|offset-distance|div 20% 拒绝|未见直接键|未列|列出|未确认|

## RA2 类型、职责与重复维护

|现有位置|保留职责|需要收敛的内容|
|---|---|---|
|ruvue-css/src/lib.rs 的 Measure、Declaration、StyleRule|声明来源、f64 单位和规则元数据|不能直接充当计算值或可写对象|
|ruvue-compiler/src/template.rs 与 rust.rs|静态键、别名、作用域及组件契约|background-color 在模板与 runtime.inc 都做规范化，需同一测试源|
|ruvue-view/src/binary/scalar.rs 与 backend 的 style/measures.rs|CssScalar、CssStep 表达缺失、非法、f32 数值和变量运算|CSS_MEASURES 和变量目标应由同一属性定义校验，保留精度边界|
|ruvue-css/src/properties.rs、ruvue-backend-ruvis/src/emit/live.rs、runtime.inc|INLINE_STYLE_KEYS 已注入运行时，Inline 解析及应用|值域、标签限制、重要性和默认值散落在多处。优先统一校验，避免再复制一套 Typed OM 值|
|style/motion/value.rs、emit/motion.inc 与 CLI css_contract.rs|端点解析、轨道生成、公开清单|max-height 路径和清单不一致。先验证插值和布局，再决定开放|
|emit/revision.rs、delta.rs、style_update.inc 与 watch_wire.rs|计算依赖、差量编码、安全事务|比较时重复解析 JSON。边名和数值限制应共享描述；宿主仍独立验证不可信输入|

Ruvis 负责 Taffy Style、Visual、MotionValue 和批量 Change。详见同版本 Ruvis 的 docs/ruvue-style-boundary.zh-CN.md。不同阶段的值类型承担不同语义，不建议合并成单一大枚举。没有证据要求新增 CSS 解析器或改动 Skia。

## WR 完成后的决策

先让同一个属性在不同入口使用一致的值语义和失效规则。模板沿用 [Vue 绑定语法](https://vuejs.org/guide/essentials/template-syntax.html)，内部借鉴 [CSS Typed OM 1](https://www.w3.org/TR/css-typed-om-1/) 的单位、维度及类型约束，声明优先级遵循 [CSS Cascade](https://www.w3.org/TR/css-cascade-5/)。Rust 业务状态变化、模板保存和样式表保存可共用宿主提交与失效处理。定位来源、覆盖顺序和可清除的内容分别由写入入口决定。

WR4 已聚合 524 个 CSS 拼写，WR5 已分类 1811 个标签属性组合，WR6–WR8 已有证据、参数校验与生成门禁。复用这些产物。运行时不加载 WebRef 或 CLI JSON。新增规则放在实际拥有语义的 Rust 模块，由现有生成器导出。全局登记的拼写数不能当作动态可写属性数。

### 支持边界

|入口|首批工作|保守边界|
|---|---|---|
|模板属性|复验 328 个带冒号组合，按元素和输入类型核对 hidden、disabled、draggable、data-*、alt 等现有路径|布尔属性区分缺失和显式值，ARIA 的 false 可能是字符串。data-* 展开要校验名称。不得按同名 IDL 成员推导绑定|
|表单状态|分别核对 input.value、checked、indeterminate、textarea.value、option.selected 的初始值、当前值与受控模型|先验证已有 v-model、:value 与 :value.prop 路径。checked、selected 的反射关系不自动开放同名动态绑定。保留编辑中输入、选区和取消处理|
|class 与 style|静态键、条件类和已登记对象值优先，按原入口验证数组、字符串与变量|维持现有类条件上限。字符串路径有自己的受限语法，不能直接继承对象路径的全部键。动态参数名、任意 CSS 文本及任意属性写入暂缓|
|样式新候选|优先 opacity、四边 margin/padding、已有颜色槽，再评估 gap 两轴与更多长度|先覆盖已支持的单位和值。负 margin 与负 padding 分开判定。透明度为合成候选，须验证命中、堆叠与透明组。动画能力逐项证明|
|资源及原生扩展|保留现有 src、source、SVG 和原生标签契约|资源切换涉及异步取消、身份与释放，不能只写字符串。115 项未确定关系保持未确定，按需求举证|
|公开 Web API|沿用已有查询和只读快照|CSSOM 写入、StylePropertyMap、全量 CSSNumericValue 运算、可变样式表与任意 DOM 创建均不作为 HMR 前提。Rust 代码变更仍重编译|

### 类型和所有权

1. **源码与声明**由 ruvue-css 保留属性、来源、顺序、重要性、单位及变量引用。复用 Measure、Declaration 与 StyleRule。属性定义区分静态声明键、对象绑定键、字符串键、计算值读取和宿主可编辑槽。例：background-color 可落到背景槽，但不能据此把它当成重置全部背景的简写。
2. **模板与依赖**由编译器在已知标签、组件 props、透传、作用域和绑定模式后选择目标。绑定保留缺失、有效、无效及显式移除的区别。优先复用已有字段和表达式。只有无法表达的语义才增加最小内部类型。保留百分比基准、变量回退与未解析值，禁止过早换算成 px。
3. **计算和执行**复用 ruvue-view 的 CssScalar/CssStep 与后端已有样式及动画类型。数值、长度百分比、颜色与关键字分别校验。仅在已有精度边界转换 f64 到 f32，检查非有限值与溢出。普通无效 CSS 按其语义处理，非法补丁整批拒绝。Ruvis 接收已降低的原生变更。
4. **覆盖与清除**样式表 HMR 只替换对应来源的声明。模板状态写入只更新绑定拥有的值。清除后重新求胜出声明，保留重要性、继承、变量、其他绑定及正在运行的动画。显式空值、删除、零和关键字分别测试。动画保留独立采样层。未来命令式写入需先明确与声明式绑定的冲突、读回时序及卸载释放。
5. **失效**按实际依赖组合选择器重匹配、继承与变量传播、文字度量、布局、绘制、合成、命中和无障碍。class、data-*、disabled 等可能影响祖先、兄弟或后代。只在依赖证据足够时跳过处理。选择器可复用不表示计算样式也可复用。

### 分阶段交付

|阶段|优先级|工作与退出条件|
|---|---|---|
|RA3|P0|基于 propertyRegistry 与 elementContracts 建立入口级正反例。消除 runtime.inc 的字符串键及 background-color 映射与模板之间的重复维护，保留不同入口的合法差别。明确 max-height、offset-distance、opacity 和两级 Vue 指令清单的范围。CLI、模板、宿主和文档对同一输入结论一致|
|RA4|P0|以 min-width 和 padding: 5px var(--gap) 为纵向用例，复用现有标量类型记录单位、变量读写及失效原因。开发期旁路记录 BR41 身份和依赖，先与冷编译逐状态比较，暂不改变提交路径|
|RA5|P0|先补齐已有表单、class、style 的设置、更新、移除和还原测试，再逐项开放通过验收的样式候选。用同一例验证静态交付与开发宿主。用例覆盖参数越界、重要声明、重挂和组件透传|
|RA6|P1|按 BR42 改进 revision.rs 的依赖比较。仅改 padding 字面分量时复用匹配，变量名、fallback、简写展开或依赖变化时重算相应范围。与冷编译核对全部变体，记录误命中和保守回退|
|RA7|P1|按 BR43 从已证明等价的变更直接生成现有 StyleEdit。首批限定 min-width 与满足协议的边距、间距。消除为比较而产生的绘制字符串重复解析。不得改变池归属和引用，保留宿主独立校验|
|RA8|P1|让模板绑定和 HMR 复用局部应用及失效处理。将开发期来源定位到实际挂载的实例，验证共享样式多消费者、列表键、插槽重投影、动画中更新和卸载重挂。禁止跨实例串写|
|RA9|P1|配对复测并封版。每个快速路径必须有冷编译、还原、异常回滚和视觉等价证据。输出可复查的性能分布和回退原因，运行 WebRef、Web 核心及受影响的视觉门禁|
|RA10|P2|按实际桌面需求单独评估 DOMTokenList、CSSStyleDeclaration 最小写入，再评估 Typed OM 只读及必要写入。须定义所有权、生命周期、错误和逐成员行为证据，未经审核不加入 Lite|

### 精准 HMR 的执行边界

定位采用模块身份、模板节点或声明来源、绑定槽和运行时实例身份。列表额外验证所属父实例和稳定键。源码偏移仅用于诊断。静态形状、状态布局、资源引用、事件绑定和选择器依赖分别比对，不能单凭散列确认等价。优先复用 WatchState、WatchFrame、PaintUsers 和现有版本协议。开发期定位信息不进入静态交付。

- 值发生变化且目标唯一、签名兼容时，求受影响实例集合，按原有事务校验、提交、确认。普通状态变化不经过 HMR 编译或传输。
- 键重复或缺失且无法证明身份、重排、插槽归属变化等情况，走已有结构差量或完整快照。新建与移除资源先核对引用关系。会话或基线版本不匹配时拒绝旧补丁，并请求重新同步。
- [StyleEdit](../../crates/ruvue-backend-ruvis/src/watch_wire.rs) 当前支持有限边名、0 至 4096 的有限长度以及 24 位背景色。min_size 不可清空。负值、百分比、透明色、未解析变量不能直接塞入这些槽。必要时走完整路径，禁止截断或静默忽略。

### 基准与验收

[BR40 历史数据](../../tools/br910/watch-cascade-audit.zh-CN.md) 来自 86f8d5f4 的隔离插桩，不能视为当前版本成绩。组件 min-width 保存至呈现中位数 265.6 ms，其中比较 95.7 ms，级联 0 次，含前端的 Style 克隆 2175 次。含变量的 padding 中位数 2287.9 ms，级联 4149 次，变体耗时 1435.3 ms，最终消息仅 841 B。前者优先减少克隆和比较，后者优先缩小依赖失效。两条路径分别衡量。

完整性能验收目标如下。库内构造单实例、重复组件、千节点列表和共享样式用例，保留历史用例作趋势参考。相同可见结果分别走状态变化、保存与还原、冷编译。固定字体、视口、DPI、渲染器与构建配置，区分首次和预热。每类至少 3 次预热、30 次采样，记录 P50、P95、分配量、峰值内存、复制次数、受影响节点、重级联、布局、损伤及传输字节。状态路径从写入至呈现，开发路径从保存至呈现，另列两者共同的宿主应用段。

建议先以预热后局部 CSS 保存至呈现 P50 不超过 250 ms、组件样式修改及还原各不超过 500 ms 为实验目标，复测后再确定门禁。不得用减少状态覆盖或放宽像素阈值换取达标。合格的纯值保存不得触发 Rust 重编译或重启。验收还需逐例比较像素、布局、焦点、选区、监听次数、默认行为及资源释放。依赖未变的无关子树不得因本次编辑出现额外重级联。

### RA3–RA5 实施边界

模板、CLI、开发和交付宿主共享 [绑定属性表](../../crates/ruvue-css/src/properties/inline.rs)。propertyRegistry 中 inlineSlot 给出规范化槽，boundString 单独限定运行时声明字符串，valueKind 和 impact 描述值域和直接影响。静态声明、变量目标、动画通道与热更槽仍分别核验。新增四边 padding 和 margin、双轴 gap 以及 opacity。长度允许有限数值、px 和百分比，只有 margin 与定位偏移允许负值。空字符串撤销覆盖。颜色支持 transparent 或 3、4、6、8 位十六进制。简写在动态标量入口只接受单值。对象键保留声明顺序。条件对象的两个分支若要求相反的简写与分边优先级，编译时拒绝，建议分别绑定各边。模板动态绑定遵循 elementContracts，补列 div 和 button 已有的 :aria-busy、:aria-hidden。Vue 语法清单与具体元素允许的指令需同时核对。

[双宿主用例](../../tools/events/ReactiveStyle.rv) 比较动态对象、运行时字符串、静态重要声明与父组件透传，对设置和还原后的像素进行断言。max-height 的过渡另见 MaxHeight 用例。offset-distance 的动画记录不授予动态写入。

开发期同时设置 RUVUE_WATCH_AUDIT=1 和 RUVUE_TRACE_DECLARATIONS=1，在已有计时输出 lower.declaration_trace 中检查变化规则的作用域、选择器、版本内规则和声明位置、标量单位、变量读写与重新分析原因。无法解析依赖时 reads 为 null。记录仅用于解释当前版本，不充当跨版本节点身份。含变量的声明仅在下述条件下复用匹配。最小宽度及含变量的 padding 修改和还原须与冷编译的 IR 和全部样式表一致。未开放公共 Typed OM 写入或直接 HMR 指令。

本轮基准限于 watch_increment_benchmark 的千节点单点改色。相同机器、开发配置、两版交替各 6 轮，各取 42 个热样本去掉前 3 个，编译至差量生成 P50 从 31.495 ms 到 32.398 ms，P95 从 43.511 ms 到 44.964 ms。两版补丁均为 48 字节，节点编码均为零。该结果不含呈现，不证明提速或端到端零复制。完整性能验收仍须覆盖状态写入、应用、内存与损伤。

### RA6–RA8 的局部更新范围

- 同一选择器、作用域和规则结构下，padding、margin、gap 的首项 px 标量变化可以复用已有子树匹配。其余标记须逐字相同并以 var() 开始，变量读取须可分析。变量名、备用值、分量数、选择器和变量写入的变化继续保守重算。计算样式仍严格比较。最小尺寸比较直接借用声明，省去为比对而复制规则。
- 仅对编译器自己的规范绘制串尝试直接生成 StyleEdit。布局之外的字节必须一致，变化项须保持键名，旧值为长度，新值通过协议校验。嵌套或有转义的布局、增删、混合变化等走原有差量判定或快照。保留结构、资源、绑定、样式池及宿主独立校验。
- 绑定与 HMR 共用解析后布局的比较和提交队列。布局补丁允许与仅绑定 opacity 的实例共存。通过 PaintUsers 和本次挂载表按当前变体重新定位，不跨重挂缓存句柄。涉及活动样式时钟、冲突绑定、滚动风险或资源限制时拒绝快速路径。超出布局预算时撤销全部实例的写入。结构变化仍经原有事务处理。

[宿主事务测试](../../tools/check-watch-transaction.py) 覆盖列表键、共享样式、重挂、插槽、无盒节点和父级变化。双实例用例注入时钟记录验证拒绝，真实像素预算触发提交后回滚。[增量基准](../../tools/watch-increment.py) 增加可选的 `--styles <测试二进制> <报告路径>`，保留默认改色基准。测试二进制由 `cargo test --locked -p ruvue-backend-ruvis --lib --no-run` 生成。

### RA6–RA8 配对复测

Windows 开发配置，以 90a339d0 加同一工作负载和计数点为基线，10% 的节点共享变化规则，修改和还原交替进行。千节点每版 6 个独立进程，万节点每版 3 个，交替先后顺序。各进程采集 7 个热样本，每组再去掉前 3 个样本。表中时间从编译开始至补丁生成，峰值工作集取各进程峰值中位数。

|节点与变化|样本/版|P50 ms 前→后|P95 ms 前→后|峰值工作集 MiB 前→后|匹配复用数前→后|
|---|---:|---:|---:|---:|---:|
|1000 padding|39|37.026→34.404|40.256→37.665|36.49→36.60|0→1002|
|10000 padding|18|395.732→330.604|417.568→353.839|230.49→230.84|0→10002|
|1000 min-width|39|30.125→31.617|33.935→40.149|36.35→36.41|1002→1002|
|10000 min-width|18|296.717→304.913|323.804→358.499|230.65→230.74|10002→10002|

每次差量比较中，padding 与 min-width 的临时字段名复制分别从 146 和 140 次降到 0。统计只涵盖比较时为字段名创建的字符串，不含补丁自有字符串或其他分配。新路径完整绘制解析均为 0，节点编码两版均为 0。两场景级联次数分别保持 2 和 1，计算数均为 2，补丁分别保持 103 B 和 75 B。匹配数含内部根。最小尺寸组总耗时上升，峰值工作集未下降。该实验不测原生布局、损伤或保存到呈现的延迟。
