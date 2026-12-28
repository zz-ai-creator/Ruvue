# DOM 事件与组件通信复审

## 入口与所有权

| 层 | 应负责的行为 | 检查入口 |
|---|---|---|
| 宿主输入 | 读取原始按键、指针与编辑器信息，应用可取消的默认动作 | [raw_input.rs](../../crates/ruvue-backend-ruvis/src/emit/raw_input.rs) |
| Rust 事件内核 | 快照祖先路径，处理捕获、目标、冒泡、监听生命周期与取消 | [Router::dispatch_path](../../crates/ruvue-runtime/src/events.rs) |
| EventTarget | 在派发入口区分激活与普通派发，将取消状态映射到返回值 | [event_target.rs](../../crates/ruvue-runtime/src/events/event_target.rs) |
| Vue 模板 | 编译监听描述、模型赋值与修饰符，组件通知遵循组件关系 | [编译器](../../crates/ruvue-compiler/src/template.rs) |
| Rust 监听器 | 在嵌套激活前交还 State 和 Tasks，派发结束后恢复调用点 | [调用转换](../../crates/ruvue-compiler/src/rust/listener.rs) 和 [监听帧](../../crates/ruvue-runtime/src/tasks/listener.rs) |
| 脚本与类型 | 将同一次派发映射为脚本可见对象，按清单验证声明 | [事件类型](../../types/events.d.ts) 和 [字段核对](../../tools/events/field_types.py) |

原生事件按输入来源选择激活与禁用边界。Rust 监听器的自定义事件经
[宿主派发分支](../../crates/ruvue-backend-ruvis/src/renderer.rs) 的 W::Dispatch
按挂载编号重新定位元素，随后调用 Router::dispatch_event。检查同一事件的重派时，
Router 先判断活动派发，再检查挂载状态。默认动作依赖本轮结果。

[脚本派发适配器](../../crates/ruvue-backend-ruvis/src/emit/web/events.js) 调用
[宿主查询](../../crates/ruvue-runtime/src/app/references/listener_document.rs)
取得事件路径和阶段序列。进入元素的每个阶段时，Rust Router 按注册顺序为模板和脚本监听器生成同一份令牌快照。
自定义事件按原始名称和捕获标志精确匹配。VM 按十进制字符串令牌查找回调，避免将 u64 转成浮点数。
脚本回调执行前检查订阅是否仍有效，模板回调执行前通过 templateClaim 核实原实例。
[CustomOrder](../../tools/events/customorder.json) 先注册模板监听，随后两次添加同一脚本监听并派发 notify。
两次都应按模板、脚本的顺序执行一次，取消结果分别记录为 TP- 和 TP-TP-。
[Rebind](../../tools/events/rebind.json) 在目标前插入兄弟节点，强制宿主重建物理句柄。
逻辑实例、模板监听与静态绑定版本不变时，宿主更新物理句柄与事件目标的双向映射，保留 Router 节点、
监听列表、已消费的 once 和动态监听站点。动态事件名实际改变时，只替换对应站点。
[RebindDynamic](../../tools/events/rebinddynamic.json) 对照浏览器的 FTP、PT、PT、PT、PT，
[RebindOnce](../../tools/events/rebindonce.json) 用指针按下和释放区分重排和真正卸载。
[RebindDialog](../../tools/events/rebinddialog.json) 在弹窗前插入兄弟节点后核对弹窗身份。
第一次 Escape 触发一次性取消监听，弹窗继续持焦。第二次 Escape 关闭弹窗且只通知一次。
上述五项纳入 Web 桌面验收。脚本场景逐帧检查目标身份、兄弟节点和监听日志，覆盖未设置可见性断言的中间状态。
若绑定版本变化需要重新注册，仍存活的脚本订阅保留 VM 令牌，旧监听记录失效。
分发顺序取自列表，不能按令牌数值排序。移除后再次注册会分配新令牌。真正卸载时释放订阅，
后来使用同一字符串 ID 的节点不会继承旧回调。
脚本从元素派发事件时，已向宿主注册的 document 和 window 监听同样按阶段读取 Router 快照。
每个阶段开始时只读取一次对应目标、事件名与捕获标志的令牌列表。调用前检查订阅，移除立即生效，
同阶段新注册的监听留待下一次派发，嵌套派发重新取快照。组件卸载时释放令牌和回调。
Rust 调用脚本监听器前先撤销一次性订阅。若脚本尚未收到该次调用，重复注册判定仍按 Rust 的活动订阅表执行。
同一回调可以取得新令牌。已在途的旧调用只释放自己的令牌，后续派发只运行新注册一次。
[脚本绑定测试](../../tools/web-bindings.cjs) 用受控交付顺序分别覆盖 document 和 window 的捕获与非捕获注册、
直接派发、从元素冒泡、显式移除与 AbortSignal。该测试不测量实际窗口线程调度。
直接向局部 EventTarget 派发，以及未注册到宿主的自定义环境监听，仍由脚本侧维护监听列表。
[Rust 控制规则](../../crates/ruvue-web/src/events.rs) 决定三种控制操作对取消和传播标记的影响。
宿主回调走当前 Rust 事件。局部派发按可取消性和当前监听器的 passive 状态查表，
编译器在构建时逐项检查脚本表与 Rust 规则一致。局部监听列表、状态写入和激活收尾仍由脚本执行。
按 [DOM 派发算法](https://dom.spec.whatwg.org/#concept-event-dispatch)，派发结束清除两种停止标记，保留取消状态。
Chrome 159 在独立 EventTarget 和 window 上再次派发同一对象时仍可能保留立即停止标记。
文档节点和元素的行为符合上述清理规则。绑定测试对所有目标采用标准规则。
按 [DOM 注册算法](https://dom.spec.whatwg.org/#add-an-event-listener)，信号取消时
[移除](https://dom.spec.whatwg.org/#remove-an-event-listener)的是原注册记录。
显式移除或 [once 消费](https://dom.spec.whatwg.org/#concept-event-listener-inner-invoke)后，
同一回调以新信号重新注册，取消旧信号应保留新记录。重复注册未生效时，取消第二个信号也应保留原记录。
[绑定测试](../../tools/web-bindings.cjs) 覆盖五种目标、捕获开关、三种注册方式和有无 WeakRef。
Chrome 159.0.8154.113 在同窗口和跨窗口各 30 例中，前两种情形共 20 例会移除新记录，
后者 10 例与标准一致。此处保留标准断言，浏览器差异单列。
根据 [Web IDL 回调接口调用规则](https://webidl.spec.whatwg.org/#call-a-user-objects-operation)，
每次调用对象监听器时都要读取 handleEvent，成员不可调用时抛出 TypeError。
[DOM 派发算法](https://dom.spec.whatwg.org/#concept-event-listener-inner-invoke)要求报告异常后继续派发。
监听器的返回值被丢弃，即使返回对象带有 then 属性也不读取。
绑定测试对独立 EventTarget 和 AbortSignal 各执行 40 组，每组连续派发同一事件两次。
Chrome 159.0.8154.113 在 handleEvent 为 null 的 16 组中没有报告异常。
其余 64 组的异常次数，以及全部 80 组的回调顺序、取消结果和派发后状态均与标准断言一致。
这些分支是单内核复审的重点。仅凭共享路径或最终日志相同，无法证明全部语义已由 Rust 统一。

## 同步边界

[监听器转换](../../crates/ruvue-compiler/src/rust/listener.rs) 在可识别的调用点生成暂停和恢复。
[监听帧](../../crates/ruvue-runtime/src/tasks/listener.rs) 把 State 和 Tasks 放回原槽，再提交
[内层请求](../../crates/ruvue-runtime/src/worker/nested.rs)。直接派发表达式恢复时已有内层结果。
显式 Tasks 请求返回时只完成登记。两种入口共用宿主的派发分支，逐项检查调用者的挂载身份。

通过 [TaskHelper](../../tools/events/TaskHelper.rv) 检查同一监听上下文经两层固有方法传递后的取消、提交、焦点与事件阶段。保留 [HelperClick](../../tools/events/HelperClick.rv) 和 [DirectClick](../../tools/events/DirectClick.rv) 作为对照。编译器按可识别的表达式和参数来源选择同步转换。递归调用、泛型方法、通过别名或任意表达式传入的 Tasks 以及存储到闭包中的调用尚不能据此认定同步。应分别重放，检查是否需要转换或诊断。

[LookupClick](../../tools/events/LookupClick.rv) 通过 `Option::and_then` 的单参数方法调用和查询结果的字面量下标取得同一元素。目标表达式先求值一次，随后归还可变借用，再进入嵌套派发。直接借用元素仍保留其来源。闭包内部、动态下标以及业务 trait 对象不据此改写。

### 按键、点击与焦点

键盘和点击监听器中的 `focus()` 请求由宿主在当前监听回调交还可变借用后处理。宿主先检查挂载身份和焦点资格，再沿既有焦点转移流程派发离开与进入事件，随后继续外层冒泡。焦点监听器可以重定向请求。旧目标离开时应能读到空的活动元素，进入事件中应读到新目标。重复请求同一目标不重复发出进入事件。这个保证止于监听器边界，同一 Rust 方法在调用 `focus()` 后立即读取自身状态，仍可能读不到焦点监听器产生的更改。

宿主提交实际焦点时再次核对实例、句柄和原生资格。若监听期间发生禁用或卸载，需按实际焦点重新同步。尚待处理的鼠标按下沿用原来的默认处理顺序。CLI 的复合 `key` 在按下默认处理结束后刷新宿主，再路由释放，保持与 `keyDown`、`keyUp` 相同的事件目标。预编辑期间按键仍由输入法掌管。

[浏览器专项](../../tools/events/focus_order_browser.py) 使用真实按键和连续两次聚焦，逐条核对事件目标、活动元素、关联目标、取消状态和可信标记。[原生专项](../../tools/events/FocusOrder.rv) 在开发与静态宿主检查顺序、焦点、关联目标和释放目标。下表中的顺序取共同祖先的冒泡监听。

| 按键 | 祖先观察到的顺序 | 释放目标 |
| --- | --- | --- |
| Delete、Backspace | focusout → focusin → keydown → keyup | Next |
| Enter | keydown → focusout → focusin → click → keyup | Next |
| Space | keydown → keyup → focusout → focusin → click | First |

## 迁移与验收

- 重新生成消费包。二进制绑定中的旧键盘计数必须为零，旧表单监听标志不得重新启用。对旧文件的拒绝必须伴随合法空绑定的正例。
- 用独立 Cargo 构建目录验证生成器与消费端。检查真实 prepare 输出，避免旧字段因复用另一份源码的构建产物而重新出现。
- [事件矩阵](../../tools/events/matrix.py) 检查真实引擎、执行模式和每一步结果。枚举夹具只能证明路径存在。对照 Rust 开发与静态宿主、JS 和 TS 的 QuickJS 与 V8 宿主。保留浏览器原始差异，单独报告规范断言。
- [原生联验](../../tools/events/joint.py) 的直接包含路径须提供与生成宿主相同的监听返回类型。测试替身需保留图片背景字段。预编辑时分别断言输入事件、提交状态、取消后的选区和失焦 change 次数。
- 性能检查使用 release 下的 standard_events、native_transactions 及运行时探针。比较前后版本时保持工具链、特性、负载与硬件相同，不从调试构建或场景总耗时推算单事件成本。

参见[事件行为与验收](../event-dispatch.zh-CN.md)及[标准优先级](../events-standard.zh-CN.md)。

### 嵌套点击的候选验收

组件库与本地视图均由 `emit_factory` 生成入口。显式声明 `Tasks` 时保留原参数位置。未声明时，仅转换后的内部方法在状态槽之后接收任务槽。挂载实例通过 `Arc::ptr_eq` 核验所有者，旧实例的回调不得写入重挂的同键实例。普通未转换方法继续使用原签名。

| 场景 | 元素来源与预期 |
| --- | --- |
| [CurrentClick](../../tools/events/CurrentClick.rv) | 从当前监听目标的相邻元素和父元素的子集合分别取得同一个复选框。第一次取消后重新读取混合状态，第二次检查状态提交和外层监听目标。 |
| [ActiveClick](../../tools/events/ActiveClick.rv) | 从活动树项查询子复选框。第一次取消后立即读到原值，第二次在外层按键冒泡前读到提交结果。 |
| [TargetClick](../../tools/events/TargetClick.rv) | 组件不声明 `Tasks`。从键盘事件目标查询复选框，再验证不同目标激活与同一目标递归抑制。 |
| [TagKeyClick](../../tools/events/TagKeyClick.rv) | 由父级委托 Backspace 和 Delete，直接点击原事件目标。返回后检查子事件写回、外层冒泡阶段及焦点。 |

四组都需在开发与静态宿主回放。生成库单测仅验证入口和参数位置。真实库消费还需重新生成组件并回放树选择和标签删除，列出实际结果后才能验收。

## 自定义事件的同步结果实验

在 Rust 模板的可变实时监听器中，编译器只对能确认来自 DOM 的元素转换单参数调用。
[SyncDispatch](../../tools/events/SyncDispatch.rv) 用同一个目标连续派发两次，并在接收方法中再派发一次。

```rust
let init = EventInit { bubbles: true, cancelable: true, composed: false };
let event = CustomEvent::new("notify", detail.to_owned(), init);
let accepted = port.dispatch_event(event);
```

这个表达式只在生成的实时入口成立。普通 Rust 方法、闭包和动态来源没有同步入口。
原来的三个参数不转换。自定义事件描述按值消费，只传递字符串详情。
编译器按源顺序求值一次，交还当前实例的状态和任务，再请求原事件内核派发。
同一实例仍存在时，结果为 `Ok(true)`、`Ok(false)` 或宿主错误。
其中 `Ok(false)` 仅表示可取消事件已被取消。已断连目标与监听器所属实例卸载是不同情况。
前者报告断连错误，后者不得把续调交给重挂实例。
`Tasks::dispatch_event` 的排队与回调语义保持独立。

用 [离线浏览器对照](../../tools/events/web_sync_dispatch.py) 读取同一份
[操作脚本](../../tools/events/syncdispatch.json)。每次真实点击应得到
`STPRBCTPRBAO`。两次 probe 都被取消，第一条 notify 被取消，第二条成功。
外层 click 冒泡时已经可以读取最终状态。真实点击的可信标记与 CLI 模拟点击分开核验。
浏览器基线不能代替生成宿主的开发和静态回放。

### 同场景跨语言验收

[Rust](../../tools/events/SyncDispatch.rv)、[JS](../../tools/events/SyncDispatchJS.rv) 和
[TS](../../tools/events/SyncDispatchTS.rv) 读取同一份 [操作序列](../../tools/events/syncdispatch.json)。
执行 `python -B tools/events/matrix.py CLI RUVIS --case SyncDispatch`。
应逐一得到 Rust 开发与静态两个结果，以及 JS、TS 分别在 QuickJS、V8 的共享与独立宿主中的八个结果。
每轮按顺序核对 probe、notify、probe、notify 的返回值为 false、false、false、true。
内层监听的取消不可泄漏到外层 click。脚本派发结束后检查 currentTarget 回到 null、eventPhase 回到 0。
检查物理输入的可信标记时，使用浏览器专项独立记录，不能将 CLI 点击改标为可信。

### 监听器实例和目标身份

[SyncImplicit](../../tools/events/SyncImplicit.rv) 的组件不声明 Tasks。两条事件都调用 preventDefault，第一条可取消，返回 Ok(false)。第二条不可取消，返回 Ok(true)。外层 click 的取消状态独立。每次点击应记录 STBCTARO。

[SyncGuard](../../tools/events/SyncGuard.rv) 在 `match` 的两条守卫中分别使用
`if let` 和带条件链的 `if let` 取得事件目标。绑定只在本条守卫的后续条件与分支内有效。
同名的普通业务对象应保持原方法调用。可取消与不可取消两次派发共用 SyncImplicit 的操作和顺序断言。

[SyncHelper](../../tools/events/SyncHelper.rv) 与 SyncImplicit 使用同一份操作序列。调用者把元素引用与事件传给两层固有方法，内层派发返回后两层都要读到已执行的目标与冒泡监听结果。含同步派发的辅助方法与调用链只能从可恢复的监听帧进入。普通 click 辅助方法仍保留原入口。

[SyncRemount](../../tools/events/SyncRemount.rv) 在相同字符串 ID 下两次卸载并重建元素。旧 WebElement 保存的是原挂载实例的编号。访问失效实例时同步派发返回 Err(WebError::Disconnected)，恢复调用者后仍可向新实例派发。若调用者自身已卸载，恢复前须验证原 Tasks 所有者的身份，禁止把续调转交新实例。

这个错误反映原生宿主的句柄生命周期。浏览器中仍被引用的脱树 DOM 节点可以执行自身监听器，事件不会经已经脱离的父级传播。应分别记录两种结果，并检查两者都不会将旧事件转给同 ID 新实例。

### 脚本监听器中的事件对象

一次宿主派发沿冻结路径依次进入捕获、目标和冒泡监听器。在同一脚本环境中，只要前一个监听器保留了引用，后续监听器就必须收到同一个事件对象。下一次点击创建新对象。运行时保存内部字段，在各个阶段更新 currentTarget、eventPhase 和取消状态。它不能依靠应用保留原型，也不能在每个监听器入口重新定义事件属性。

[JavaScript 用例](../../tools/events/WrapperJS.rv) 和 [TypeScript 用例](../../tools/events/WrapperTS.rv) 依次让捕获监听器清除原型、冻结对象、换上带读取与成员检查陷阱的原型。后续监听器借用 Event 原型访问器核对目标与阶段。换上新原型后，业务代码直接读取继承属性仍然受新原型影响。派发结束后保留的对象应当返回空的 currentTarget、阶段 0 和空路径。连续三次点击和检查应依次留下 123/、123/123/、123/123/123/。检查工具分别运行两个引擎的共享和编译模式，沿用同一份[操作序列](../../tools/events/wrapper.json)。

### 移除旧入口时的反例

七参数键盘方法监听器在模板检查时即失败。迁移到一个 KeyboardEvent，或使用显式调用选择字段。对于接收任意 Rust 表达式的方法体，快速检查无法证明旧 WebElement 三参数派发已经移除。验收时还要执行完整 Rust 检查，单独保留三参数调用，确认唯一错误为 WebElement 找不到 dispatch_event 的 E0599，避免由无关导入错误造成假通过。另用一个 CustomEvent 的模板调用和 Tasks 回调作正向对照。普通 Rust 库代码不能调用模板编译器专用的同步表达式。


### 监听器内再次派发

[Web 绑定测试](../../tools/web-bindings.cjs) 用模拟宿主启动一次外层点击。目标监听器向元素同步派发新事件，文档监听器分别尝试重新派发内层与外层事件，两次都必须抛出 InvalidStateError。随后文档监听器取消内层事件并抛出异常。异常只报告一次，内层派发返回 false，外层仍按原路径冒泡，保留原事件对象和取消状态。两次派发结束后，各自的阶段均应归零。测试分别覆盖提供和缺少 WeakRef 的环境。

运行 `node --expose-gc tools/web-bindings.cjs` 可独立检查这段行为。外层的信任标志由测试宿主注入，不能据此推断真实设备输入来源。原生路由和两种脚本引擎仍须另行联验。
