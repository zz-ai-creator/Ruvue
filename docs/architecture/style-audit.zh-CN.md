# RA0–RA2 属性与样式审计

基线为 Ruvue 002cf5f6 和 Ruvis 8d56202。两边 crates 快照相同。仅做源码与已提交证据盘点，未重新执行行为测试。范围为展示和必要交互，不统计完整浏览器规范覆盖率。

WR3–WR5 复验已采用 Ruvue 60ee1188 的 paint.rs 清单修正。

## RA0 范围与判定

[HTML](https://html.spec.whatwg.org/multipage/dom.html) 的内容属性与反射属性分开。Ruvue 还有 switch、text、drawing、surface 等原生或扩展词，不能把 75 个元素合计当作标准 HTML 标签数。按 [Vue 指令](https://vuejs.org/api/built-in-directives.html) 区分模板语法、组件输入、事件与透传。按 [DOM](https://dom.spec.whatwg.org/)、[CSSOM](https://drafts.csswg.org/cssom/) 和 [Typed OM](https://drafts.css-houdini.org/css-typed-om-1/) 分开标记对象、成员与能力来源。只选取与本框架相关的候选成员，包括属性族占位符，不涵盖上游所有重载、构造器和数学接口。

## RA1 五维矩阵

[机器矩阵](style-matrix.json)由 [离线脚本](../../tools/style_matrix_audit.py) 生成。根目录运行 python tools/style_matrix_audit.py。输入是已提交的 [能力快照](../reference/capabilities.json)、[单声明探针](../reference/css-probes.json) 和 CLI 从共享属性表导出的 propertyRegistry。矩阵只供审计，永远不参与授权。生成代码须遵守 [Lite 契约](api-contract.zh-CN.md)。

- 2172 行元素与属性族组合。static 的 listed 表示 attributes 中出现原名。reactive 的 colon 表示明确列出带冒号形式，共 324 项。syntax 是 361 个事件或指令语法项。其余 1487 项未见对应冒号标记，不等于拒绝。通配符、别名和透传须回查原契约，不把 data-* 展开成无限多个属性。
- Vue 20 行。rustView.directives 列出 10 项，顶层仅 6 项，差额为 v-else、v-else-if、v-text、v-slot。两层范围要分别查。另 5 项模板机制为受限子集，5 项上游指令无清单证据。静态对象键、类条件上限 8、组件声明优先及根属性透传见 rustView 和 [语言规范](../language.zh-CN.md)。
- CSS 524 行（含此前未枚举的 22 个解析器前缀拼写）为属性名及自定义属性族并集。refs 的 frozen 和 examples 分别指向 probes 与 cssProbes 的零基下标，保留全部 496 和 167 条样本。冻结探针 233 条部分接受、248 条拒绝、15 条重置拒绝。不可将一条声明的解析结果提升为所有值可绘制。cursor、flex-direction、flex-flow、flex-wrap、user-select 有多种观察结果，需按标签和值查证。
- reactive 的 key 是 22 个发射键加 background-color 规范化入口，不能推断任意单位和标签。variableTarget 是 23 个变量计算目标，与直接绑定各自判定。custom-subset 仅涵盖受限数值、px、百分比及指定数学表达式。class 和 style 根绑定也受控件及视口限制。
- web 的 snapshot 仅表示 Rust 原生 StyleSnapshot 中存在宽高、透明度、层级等字段。DOM 14、CSSOM 19、Typed OM 30 项候选均未在快照的 web 精确成员列表中命中。not-listed 不否认已有原生方法。references/dom.rs 中有 get_attribute、class_list、class_name，DomTokenList 只读。references.rs 的 computed_style 返回可空快照。effects.rs 有原生动画入口。不得由此推导出可写 CSSOM 或 Typed OM。
- animation 分列 animations 和 transitions，两表各 24 个名称。hmr 的 slot-candidate 是 17 个可能降低到边距、间距、最小尺寸或纯色槽的名称，不保证能用快速路径。inline-subset 仅指匿名单层全段包装的 class。其余可能通过结构差量或快照更新。? 为证据不足，- 为本行未建模。所有观察均不等于运行验收通过。

|属性|静态|响应式|Web 或原生读取|动画|局部热更新|
|---|---|---|---|---|---|
|width|查探针值|长度及变量|原生快照|列出|未确认专用槽|
|min-width|查探针值|长度及变量|未列|未列|限定已有像素值|
|padding|查探针值|统一值，变量可达分边|未列|列出|仅已降低的边|
|opacity|查探针值|未见直接键|原生快照|列出|未确认|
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

## 实施顺序与验收

1. RA3 先统一属性元数据与查询生成。按元素、入口、值、操作和平台给出拒绝原因。优先查证 max-height、offset-distance、opacity、变量目标及两级 Vue 清单。验收要求同一正反例同时匹配 CLI、模板、宿主和文档。
2. RA4 建立失效分类。分开选择器、继承、变量、几何、文字度量、绘制、命中测试及无障碍。以 [BR40](../../tools/br910/watch-cascade-audit.zh-CN.md) 的 min-width 和含 var() 的 padding 为首批反例，分别记录克隆和级联次数。
3. RA5 补齐受限模板动态值，优先透明度、分边间距和颜色。每项验证设置、修改、清除、还原、重要声明、重挂及无效输入，开发宿主和静态交付结果一致后才列入清单。
4. RA6 先定绑定与命令式写入的所有权、覆盖、清除和读取时序，再开放 DOMTokenList 与 CSSStyleDeclaration 最小写入。RA7 只为已验证的类型提供 Typed OM 子集。未知单位与过载默认拒绝。
5. RA8 共用事务路径，保持动画值与底层声明分离。RA9 用稳定身份、兼容签名及依赖槽复用响应式更新。RA10 用直接状态写入和 HMR 配对测量，核对像素、事件、选区、焦点和回滚。遇到未证明等价的结构变化保留完整验证。
