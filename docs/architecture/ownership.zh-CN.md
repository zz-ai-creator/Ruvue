# 模块、状态与标准所有权

[工作区](../workspace.zh-CN.md) · [合入规则](integration.zh-CN.md)

**行为负责人决定标准解释，状态所有者决定何时写入和释放，集成人决定如何组合。** 三个角色可以由同一人承担，每个决定只能有一个最终签收人。这里指定长期角色，不指定某个聊天会话或虚构人员账号。

## 包依赖与职责

箭头代表生产期直接 Cargo 依赖。表内简称省略 `ruvue-`，外部依赖仅列对边界有决定意义的部分。根工作区外的 V8 也纳入。

| 包 | 生产依赖 | 责任人及其唯一决策 | 不应承担的内容 |
|---|---|---|---|
| `ruvue` | runtime、Ruvis，可选 quickjs / v8 | 应用入口负责人。`lib.rs` 统一导出类型，管理 feature、应用入口与原生扩展可见性 | 不放解析、标准算法或同义包装 |
| `ruvue-parser` | 无 | 源文件负责人。`lib.rs::parse` 识别 SFC 外层块、原始属性、借用范围与字节位置 | 不解析指令、CSS 级联和组件类型 |
| [ruvue-css](../../crates/ruvue-css/src/lib.rs) | cssparser、cssparser-color、serde | 样式语法、属性值、媒体条件与关键帧 | 不拥有活动场景和节点状态 |
| `ruvue-compiler` | parser、view、web、css | 编译负责人。`resolver.rs`、`template.rs`、`setup/`、`rust/` 负责作用域、导入、编译期类型、模板表达式、组件接口及诊断位置 | 不拥有活动节点、焦点、渲染资源或 VM 会话 |
| `ruvue-view` | serde、crc32fast、ruvue-web、svgtypes | `svg.rs` 校验静态和绑定的 SVG 几何数据，不持有图片或原生句柄。 视图协议负责人。`lib.rs`、`binary*`、`pool.rs` 负责表达式和传输结构。`event_binding.rs`、`web.rs` 消费 Web 事件定义并承载监听计划、变更位及额度 | 不依赖 compiler、runtime 或后端。共享数据类型不获得资源生命周期 |
| `ruvue-web` | serde | Web 规则负责人。`events.rs` 统一维护原生事件名、接口、目标、传播、取消、字段和单位。`geometry.rs` 和 `selectors.rs` 持有几何值、矩阵、借用式匹配及错误。runtime 直接重导出同一类型 | 不拥有 Document、宿主通道、第二棵树、VM、场景或时钟 |
| `ruvue-runtime` | view、web | 运行时负责人。`native_view.rs`、`worker.rs`、`session.rs`、`app/` 管理实例与代次、提交回滚、引用、订阅、调度及释放。`events/` 管理真实派发 | 不反向依赖构建器或引擎实现，不以脚本运行规则作为 Rust 前提 |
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
| 活动节点、逻辑父链、物理句柄 | 宿主 `emit/runtime.inc::Live / Mounted` 管理映射，Ruvis 拥有物理场景 | `emit/web.inc::WebTree` 借用挂载结果。`emit/standard.inc` 通过挂载父链取事件路径。覆盖层换绘制父级不自动换逻辑父级 |
| 样式值、可见布局、裁剪 | 样式实现计算值，宿主提交，Ruvis 提供真实布局和裁剪 | CSSOM 与几何读取按既有快照时点，明确逻辑像素与设备像素。不从上一次可见值猜测当前不可见节点 |
| 监听、派发状态、原生令牌 | runtime 的 Router 管传播，WebHooks 管原生登记，组件作用域负责释放 | 模板监听和动态监听共享路由。不能把 Worker 通知当作尚未结束的同步派发 |
| 定时器、观察器、异步回调 | 组件和 runtime 作用域持有任务，宿主按变更或截止时间唤醒，VM 负责脚本对象 | 允许用户显式定时。禁止固定轮询补偿丢失通知。销毁必须解除原生监听并使迟到回调无效 |
| 窗口、显示器、Drawing、Surface、GPU、虚拟网格、Tasks、诊断 | 原生模块和宿主按各自资源生命周期持有。参见 `graphics.rs::DrawingSource`、`surface.rs`、`tasks.rs::TaskPort` | 独立原生 API。Web Canvas 可以消费已有原生绘制能力，不把 GPU 资源管理包装成 Web 标准 |

## 标准边界

### Vue 模板与 HTML

Vue 负责指令、插槽、`v-model`、组件事件和修饰符写法。元素负责人决定源标签、属性适用性、焦点资格、表单、键盘激活、默认动作与可访问性。`compiler/src/event_binding.rs::compile` 处理声明的组件 emit 与原生事件同名时的选择。原生监听计划由 `view/src/event_binding.rs::lower` 共享。组件 emit 不自动加入 DOM 冒泡路径。

`compiler/src/lib.rs::TAGS` 混有标准与原生名称。`apps/cli/src/elements.rs`、`backend/src/validate.rs` 和宿主控件代码各有相关判断。建议 HTML 负责人先在 compiler 内统一静态规则与类别，保留组件导入优先级、源位置和原生扩展隔离。动态 checked、focus、选择、表单提交和弹层仍在对应动作发生处写入。`role` 仅声明语义，不能给普通 div 附送按钮的聚焦或键盘行为。

### CSS 与 Web API

CSS 语法、取值、媒体条件和关键帧由 ruvue-css 解析。编译器解析样式表依赖与作用域，后端结合节点、父样式、状态和视口执行级联并应用到 Ruvis。

Web 负责人决定查询、返回值、错误、单位、快照与回调可观察时序。`querySelector` 的受限选择器不是整套 CSS 选择器。两者复用源标签、类与身份事实，分别诊断不支持的语法。样式读取使用现有计算结果，不能再运行第二套级联。原生场景缺少几何时不得凭相似方法名补造数据。

### Events 与 Web API

事件负责人维护 `ruvue-web/src/events.rs::Spec`、事件字段和传播规则。`ruvue-web/src/events.rs::propagation` 按目标到根的索引生成捕获、目标与冒泡步骤，`Phase::number` 将阶段映射为 DOM 数字。runtime 的 `events.rs::Router` 负责同步派发和监听器生命周期。宿主将原生输入映射到逻辑目标。HTML 负责人按具体元素决定默认动作的时序、是否可取消与回滚。不能假设所有默认行为都在冒泡结束后发生。

脚本主动调用 `dispatchEvent` 时，Rust 返回元素路径和派发步骤。独立 EventTarget 与 Document 的固定路径由同一 Rust 规则预生成。脚本按步骤访问当前 VM 的回调和事件对象，保留 detail 身份，各阶段开始时才读取监听列表。

原生输入触发的 `WebElement.addEventListener` 和模板监听由 Rust Router 同步调度，取消、停止传播及被动监听均在当前事件内生效。`emit/web/events.js` 的异步清理只回收已卸载的订阅。Rust 主动拉取的 `Subscription::drain` 返回 `EventNotice`，只供事后观察。解绑、once、捕获标志、重复登记、重入和卸载须用相同输入序列核对。

### Rust、JS、TS 与原生实现

Rust 定义行为和测试预期。JS 负责对象身份、类型转换、异常、回调与垃圾回收。TS 使用同一套脚本绑定，通过类型声明进行静态检查。
