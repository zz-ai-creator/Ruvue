# AG2–AG3 · 模块、状态与标准所有权

[冻结基线和实测](ag0-ag3.zh-CN.md) · [合入规则](integration.zh-CN.md)

下文 M 为本地冻结主线，C 为 CSS 与事件综合候选，W 为 Web 分支。文件名相对各自包的 `src/`。涉及新增或变化的实现以 C、W 标注。**行为负责人决定标准解释，状态所有者决定何时写入和释放，集成人决定如何组合。** 三个角色可以由同一人承担，每个决定只能有一个最终签收人。这里指定长期角色，不指定某个聊天会话或虚构人员账号。

## 包依赖与职责

箭头代表生产期直接 Cargo 依赖。表内简称省略 `ruvue-`，外部依赖仅列对边界有决定意义的部分。根工作区外的 V8 也纳入。

| 包 | 生产依赖 | 责任人及其唯一决策 | 不应承担的内容 |
|---|---|---|---|
| `ruvue` | runtime、Ruvis，可选 quickjs / v8 | 应用入口负责人。`lib.rs` 统一导出类型，管理 feature、应用入口与原生扩展可见性 | 不放解析、标准算法或同义包装 |
| `ruvue-parser` | 无 | 源文件负责人。`lib.rs::parse` 识别 SFC 外层块、原始属性、借用范围与字节位置 | 不解析指令、CSS 级联和组件类型 |
| `ruvue-compiler` | parser、view、web、css | 编译负责人。`resolver.rs`、`template.rs`、`setup/`、`rust/` 负责作用域、导入、编译期类型、模板表达式、组件接口及诊断位置 | 不拥有活动节点、焦点、渲染资源或 VM 会话 |
| `ruvue-view` | serde、crc32fast、ruvue-web、svgtypes | `svg.rs` 校验静态和绑定的 SVG 几何数据，不持有图片或原生句柄。 视图协议负责人。`lib.rs`、`binary*`、`pool.rs` 负责表达式和传输结构。`event_binding.rs`、`web.rs` 消费 Web 事件定义并承载监听计划、变更位及额度 | 不依赖 compiler、runtime 或后端。共享数据类型不获得资源生命周期 |
| `ruvue-web`（W） | serde | Web 规则负责人。`events.rs` 统一维护原生事件名、接口、目标、传播、取消、字段和单位。`geometry.rs` 和 `selectors.rs` 持有几何值、矩阵、借用式匹配及错误。runtime 直接重导出同一类型 | 不拥有 Document、宿主通道、第二棵树、VM、场景或时钟 |
| `ruvue-runtime` | view，W 另依赖 web | 运行时负责人。`native_view.rs`、`worker.rs`、`session.rs`、`app/` 管理实例与代次、提交回滚、引用、订阅、调度及释放。`events/` 管理真实派发 | 不反向依赖构建器或引擎实现，不以脚本运行规则作为 Rust 前提 |
| `ruvue-backend-ruvis` | compiler、view | 宿主负责人。`emit.rs`、`emit/`、`style.rs`、`validate.rs` 将计划降低为 Ruvis 可执行代码。生成的宿主持有映射、场景和实际资源 | 生成器本身不需要因生成代码而新增 runtime 或 Ruvis 依赖，不重写标准语法 |
| `ruvue-build` | backend-ruvis、compiler | 构建负责人。`project.rs`、`registry.rs`、`bindings.rs`、`host_features.rs` 和 `lib.rs` 管项目图、生成输入、依赖、能力探测和宿主装配边界 | 不决定元素默认行为或 Web 支持范围。避免各能力各写一套字符串补丁 |
| `ruvue-quickjs` | runtime、rquickjs | QuickJS 负责人。实现 runtime 定义的 `ScriptEngine`，处理引擎值、异常、执行中断和资源回收 | 不另做一套 DOM/事件实现 |
| `ruvue-v8` | runtime、v8 | V8 负责人。与 QuickJS 同契约，独立 manifest 和锁文件。quickjs 只作开发依赖 | 不使 V8 成为纯 Rust 或 QuickJS 的必需依赖 |
| `ruvue-cli` | backend-ruvis、build、compiler、parser | 工具负责人。`project.rs`、`dynamic.rs`、`cache.rs`、`ruvis.rs`、`elements.rs`、`web_api.rs`、`toolchain.rs` 编排命令、预览、查询、诊断与证据。runtime 是开发依赖 | CLI 展示领域决定的事实，库不得导入 CLI。既有登记在迁移前继续作为唯一记录 |

**跨库但不新建包的职责。** VS Code 扩展 `editors/vscode/extension.cjs` 与预览消费匹配版本的 CLI。`types/`、`tools/docs.py` 和生成参考属于发布投影。`examples/`、原生宿主和脚本场景是消费者。工具负责人保证可发现性，领域负责人签收意义，发布负责人核对实际打包内容。Ruvis 是外部原生能力提供者。Ruvue 对外承诺不足时诊断并记录，不向下要求同名 Web API。

## 可变状态由谁写

| 事实 | 唯一写入与释放点 | 允许的读取方式 |
|---|---|---|
| 原始标签、模板站点与表达式 | compiler 产生，view 传输 | CSS、元素检查、Web 查询保留源标签。`layout_tag("summary")` 用于布局，不应把 summary 当作 button 匹配 |
| 组件实例、键、代次 | runtime 的 `native_view.rs::current / after_commit / finish_reproject / retire` | Worker 的迟到结果按实例代次校验。重排不按行号认人，卸载和重挂必须区分 |
| 活动节点、逻辑父链、物理句柄 | 宿主 `emit/runtime.inc::Live / Mounted` 管理映射，Ruvis 拥有物理场景 | `emit/web.inc::WebTree` 借用挂载结果。C 的 `emit/standard.inc` 通过挂载父链取事件路径。覆盖层换绘制父级不自动换逻辑父级 |
| 样式值、可见布局、裁剪 | 样式实现计算值，宿主提交，Ruvis 提供真实布局和裁剪 | CSSOM 与几何读取按既有快照时点，明确逻辑像素与设备像素。不从上一次可见值猜测当前不可见节点 |
| 监听、派发状态、原生令牌 | runtime 的 Router 管传播，C 的 WebHooks 管原生登记，组件作用域负责释放 | 模板监听和动态监听共享路由。不能把 Worker 通知当作尚未结束的同步派发 |
| 定时器、观察器、异步回调 | 组件和 runtime 作用域持有任务，宿主按变更或截止时间唤醒，VM 负责脚本对象 | 允许用户显式定时。禁止固定轮询补偿丢失通知。销毁必须解除原生监听并使迟到回调无效 |
| 窗口、显示器、Drawing、Surface、GPU、虚拟网格、Tasks、诊断 | 原生模块和宿主按各自资源生命周期持有。参见 `graphics.rs::DrawingSource`、`surface.rs`、`tasks.rs::TaskPort` | 独立原生 API。Web Canvas 可以消费已有原生绘制能力，不把 GPU 资源管理包装成 Web 标准 |

## 标准边界

### Vue 模板与 HTML

Vue 负责指令、插槽、`v-model`、组件事件和修饰符写法。元素负责人决定源标签、属性适用性、焦点资格、表单、键盘激活、默认动作与可访问性。`compiler/src/event_binding.rs::compile` 处理声明的组件 emit 与原生事件同名时的选择。原生监听计划由 `view/src/event_binding.rs::lower` 共享。组件 emit 不自动加入 DOM 冒泡路径。

C 的 `compiler/src/lib.rs::TAGS` 混有标准与原生名称。`apps/cli/src/elements.rs`、`backend/src/validate.rs` 和宿主控件代码各有相关判断。建议 HTML 负责人先在 compiler 内统一静态规则与类别，保留组件导入优先级、源位置和原生扩展隔离。动态 checked、focus、选择、表单提交和弹层仍在对应动作发生处写入。`role` 仅声明语义，不能给普通 div 附送按钮的聚焦或键盘行为。

### CSS 与 Web API

CSS 负责人决定语法、作用域、匹配、优先级、继承、变量、状态失效与计算值。`compiler/src/css.rs::parse`、`css/media_logic.rs`、`css/supports.rs` 和 `sheets.rs` 是源端入口。C 的 `backend/src/style.rs::cascade / match_tree` 仍需节点、父样式、状态和视口。由样式负责人签收规则，宿主负责人签收对 Ruvis 的赋值和清理。

Web 负责人决定查询、返回值、错误、单位、快照与回调可观察时序。`querySelector` 的受限选择器不是整套 CSS 选择器。两者复用源标签、类与身份事实，分别诊断不支持的语法。样式读取使用现有计算结果，不能再运行第二套级联。原生场景缺少几何时不得凭相似方法名补造数据。

### Events 与 Web API

事件负责人维护 `view/src/events.rs::Spec`、事件字段和传播规则。runtime 的 `events.rs::Router`、`events/event_target.rs::propagation` 负责派发。宿主将原生输入映射到逻辑目标。HTML 负责人按具体元素决定默认动作的时序、是否可取消与回滚。不能假设所有默认行为都在冒泡结束后发生。

脚本的 `WebElement.addEventListener` 和模板监听由 Rust Router 同步调度，取消、停止传播及被动监听均在当前事件内生效。`emit/web/events.js` 的异步清理只回收已卸载的订阅。Rust 主动拉取的 `Subscription::drain` 返回 `EventNotice`，只供事后观察。解绑、once、捕获标志、重复登记、重入和卸载须用相同输入序列核对。

### Rust、JS、TS 与原生实现

优先由 Rust 定义行为和测试预期。JS 保留对象身份、类型强制、异常、回调与垃圾回收。TS 做声明与静态校验，执行经过同一脚本绑定。当前 `emit/web/geometry.js` 仍有同步几何运算，W 用同一组矩阵向量核验。不要为消除代码行相似而引入 UI 同步往返。C 的观察器裁剪与比例计算和 JS 参数校验是下一阶段排查重叠的实际位置。

## 建库决定

| 候选 | 决定 | 进入下一步前必须证明 |
|---|---|---|
| `ruvue-web` | 保留 W 的独立库。当前范围是值类型与纯算法 | 只通过现有 app 入口导出同一类型。`ScrollAlignment::distance`、相交比例或阈值规则仅作为以后候选，先证明无 Host、VM、线程与队列依赖 |
| `ruvue-css` | **唯一优先独立的新库候选**，尚未批准实施 | 先把 compiler 中 Measure、Declaration、StyleRule、媒体条件、关键帧与诊断位置作为一组评估。目标依赖为 compiler → css，必要时 backend → css。css 不反向引用 compiler、UiNode、runtime、Ruvis。文件解析路径留在 sheets，节点匹配和最终赋值先留原处。用现有正反例证明错误位置、级联与输出不变 |
| `ruvue-html` | 先做独立职责，留在 compiler 内 | 分开标准标签、组件名与原生扩展。确认多个生产消费者需要同一纯规则且不依赖组件解析、宿主状态或布局标签后再拆 |
| `ruvue-template` | 留在 compiler 内 | C 的 `template.rs::lower` 同时借用 Component、ComponentApi、Rust、setup 和 styles。只有去掉这些反向依赖且不复制 AST 才重评 |
| `ruvue-events` | 保持共享词汇在 view，派发在 runtime | 当前监听计划有多个消费者，拖放和表单还依赖 runtime 错误与时限。单独建库必须真正减少耦合且不再建一条事件通道 |
| 绑定、能力注册、宿主工具总库 | 不新增 | 优先将已有登记按领域归属，沿用现有 CLI、build 与模型。不能以公共工具库汇集相互依赖的规则 |

### CSS 拆包前的两个具体依赖

- C 的 `css/supports.rs:218–222` 直接引用 `crate::font_variants`。字体变体的文法与判定应随纯规则一起评估，让 @supports 与实际声明使用同一判定。字体加载、平台回退和字形测量留给原持有者。
- C 的 `css.rs:144,235` 调用 `css_diagnostics::warn`，现有实现用线程局部状态捕获前端和后端警告。纯规则只产生与位置相关的诊断事实，编译端保留源路径、警告捕获与输出策略。拆分前须对照外部样式和严格模式的文件、字节位置、去重以及错误恢复，不能复制捕获器或让 css 反调 compiler。

任何拆包都要回答四个问题。是否有可以单独验证的规则？是否存在明确的消费者或隔离收益？生产依赖能否单向且不复制结构？发布和验收成本能否承担？有一项不成立就先保留内部模块。文件长度、会话数量或目录看起来空都不是充分理由。
