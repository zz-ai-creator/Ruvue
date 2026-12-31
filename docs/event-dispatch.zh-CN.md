# DOM 事件与 Vue 组件通信

[事件参考](reference/events.zh-CN.md)列出当前支持范围。以下记载派发约束、跨宿主差异与测试条件。Rust 裸方法接收事件，在同步监听器内调用 `e.snapshot()` 可为异步任务保留当时的公共字段。监听结束后调用返回 `None`。快照记录取得时的取消状态，此后调用 `prevent_default()` 不会改写已有快照。匿名元素的 ID 可以相同，使用 `composed_path().current_index()` 区分当前位置。

[事件架构复审](architecture/events-review.zh-CN.md)

## 长期原则

Ruvue 内部自主选择 Rust 数据结构、借用、缓存和调度方式。外部以可观察的 Web 行为为准。优化必须保持事件顺序、传播、取消、模型可见时机、焦点和卸载语义。

CSS 负责视觉设计与布局。HTML 元素和属性承担功能，优先采用原生语义、表单、无障碍和默认行为。HTML、WHATWG DOM 及相关 Web 规范决定事件类型、传播、取消和时机。Vue 负责组件组织、模板、插槽、属性和监听器透传、双向绑定及组件独有事件。Rust Web API 承担复杂交互。对齐组件库的视觉和功能时，保留原始 DOM 事件。组件封装不得用同名自定义事件改变原生事件语义。

原生事件的唯一清单为 [ruvue-web::events](../crates/ruvue-web/src/events.rs)。查找事件使用 `Kind::parse("beforeinput")`，读取 `spec()` 获取接口、目标、冒泡、可取消和 composed 定义。`Conditional` 表示依实际上下文判断。字段从 `fields()` 和 `field_contract()` 读取。HTML 事件名保持原始大小写，Vue 的 @、v-on、修饰符及组件 emits 在绑定层解析。渲染器可用性由绑定层另行报告。新增原生事件须以对应 Web 规范为依据，并补齐真实触发和取消测试。

遵循 [DOM](https://dom.spec.whatwg.org/#events)、[HTML](https://html.spec.whatwg.org/multipage/interaction.html)、[UI Events](https://w3c.github.io/uievents/)、[Input Events](https://www.w3.org/TR/input-events-2/) 和 [Pointer Events](https://www.w3.org/TR/pointerevents3/)。[Vue 3](https://vuejs.org/guide/essentials/event-handling.html) 补充模板语法、[透传](https://vuejs.org/guide/components/attrs.html)、[组件事件](https://vuejs.org/guide/components/events.html)和[双向绑定](https://vuejs.org/guide/components/v-model.html)。React 合成事件只用于行为对照。控件库不得改变原生事件的类型、时序和取消资格。

Rust 是唯一语义内核。Ruvis 提供设备、命中和默认动作。使用逻辑树，跳过布局匿名盒，保留真实 span 和组件根元素。UI 更新与事件执行分离，模型同步写入，合并渲染。热更新不得重复注册。没有能力时诊断，禁止静默退化、组件名特判和旧接口别名。

## 监听与命名

- HTML 原生事件名使用小写，例如 click、dblclick、beforeinput、input、change、keydown、focusin、pointerdown、compositionend、dragover、drop、submit、animationend。模板 v-on:click 与 @click 等价。addEventListener 使用事件本名，区分大小写。
- @input="handle" 接收事件。@input="handle()" 不传参。@input="handle($event.target.value)" 传值。@click="select(item.id, $event)" 按表达式顺序传参。组件事件的裸方法接收全部发送参数，显式 $event 指首个参数。
- 支持 @[name]、v-on="listeners"。动态名变化卸载旧监听，null 移除。对象语法不解析修饰符。按 Vue 顺序应用 .stop、.prevent、.self、系统键、.exact、按键别名及鼠标键。区分 .prevent.self 和 .self.prevent。capture、once、passive 是安装选项，passive 不得取消。按触发实例跟踪 once。
Vue 组件使用 PascalCase，模板参数和监听使用 kebab-case，Rust 枚举 Change、UpdateModelValue 分别对应 change、update:modelValue。禁止使用 click.native 或把组件所有同名事件再向根转发。

## 派发、对象与生命周期

1. 在 UI 线程同步构造路径。捕获从根至目标父级，目标先捕获后普通，再按 bubbles 向上冒泡。每次调用阶段独立快照，移除立即生效，once 先注销。允许嵌套新事件，拒绝同一事件重派。卸载后禁止陈旧默认动作。
2. target 指发起目标，currentTarget 随监听器变化，派发后为空。eventPhase 在派发后为 NONE。公开 type、timeStamp、bubbles、cancelable、composed、isTrusted、defaultPrevented、composedPath()。Rust 用 event_type()、target()、current_target()、prevent_default()、stop_propagation()、stop_immediate_propagation()。快照只能显式复制供异步读取，不能延迟取消原事件。
3. preventDefault 只取消可取消的非被动监听中的默认动作。stopPropagation 不取消动作，stopImmediatePropagation 还阻断当前节点剩余监听。dispatchEvent 同步返回未取消与否，合成事件不可信。自定义 DOM 通知用 CustomEvent.detail，默认 bubbles、cancelable、composed 均为 false。
4. 文本框 beforeinput/input 使用 InputEvent，输入值从 target.value 获取。记录 data、inputType、isComposing，删除时 data 可为空。change 是 Event。checkbox、radio 的 input 为 Event。click 是 PointerEvent，具有 MouseEvent 坐标和修饰键。按规范区分 KeyboardEvent、FocusEvent、CompositionEvent、WheelEvent、DragEvent、ClipboardEvent、SubmitEvent、AnimationEvent、TransitionEvent。不得把任意 Element 当作带 value 的输入控件。
5. Rust 目标写法为 fn changed(&mut self, e: InputEvent) 和 fn save(&mut self, e: PointerEvent)。事件在监听期间有效，外部代码不得持有宿主可变借用。调用前释放路由表借用。执行同步用户代码时不得重借同一 &mut State 或 Scene，不用 unsafe 延长生命周期。未经验证的重入必须显式报告。

## Rust EventTarget 派发期与重入验收

`Router::dispatch_event` 在查找目标前检查事件是否正在派发。监听器移除当前节点后，重派同一事件仍返回 `Error::Reentrant`，外层的目标、当前监听位置和阶段保持不变。回调结束后，再向已卸载节点派发才返回 `Error::Unmounted`。向新目标重新派发时，已取消的事件继续返回 `Ok(false)`。

### 嵌套派发与编辑器暂态值

需要在下一行读取派发结果时，在 Rust 模板监听器内使用 `port.dispatch_event(request)`。其中 `request` 是一个 `CustomEvent`。编译器在调用点释放状态借用，内层监听结束后再恢复外层方法。取消返回 `Ok(false)`，已断连的旧引用返回 `Err(WebError::Disconnected)`。可用的元素来源和调用位置见[同步派发约束](events-standard.zh-CN.md)。普通 Rust 库代码不能直接调用该模板表达式。

以下方式适用于外层方法返回后再读取结果的场景。

在 Rust 组件监听器中使用 `tasks.dispatch_event(&node, name, detail, init, apply)`。调用返回值说明请求是否成功入队。当前监听器交还状态借用后，宿主按队列顺序在同一事件内派发，随后用新的状态借用执行 `apply`。在回调中读取结果，`Ok(false)` 表示可取消事件被取消，派发失败由 `Err` 表示。需要依赖派发结果的操作应放进回调。底层 `Router::dispatch_event` 仍同步返回。

`tools/events/HelperClick.rv` 检查监听器通过带有 `&WebElement` 参数的普通固有方法触发点击。第一次取消时复选框恢复未勾选和不确定状态。第二次点击依次触发 input 和 change，方法返回前能读到提交值。两次返回后外层监听器仍指向原按钮。`TaskHelper.rv` 在两层方法之间传递当前监听器的 `Tasks`，分别放在首位和末位。编译器让两次调用共用当前监听帧，派发后重新借用组件状态。其他任务上下文、异步和泛型方法不适用这项转换。

`tools/events/PreeditModel.rv` 同时检查父级捕获和帧后读取。预编辑文本可通过 DOM 读取，选区按 UTF-16 代码单元计数。输入 😀 后折叠选区为 [2,2]，此时 v-model 仍为空。提交你后选区为 [1,1]，失焦只发一次 change。密码事件不暴露文本、组合数据或选区。取消预编辑时恢复原选区内容，组合更新和对应的输入事件使用空串。该行为与部分浏览器自动化输入记录有差异，不能把空串规则用于普通删除。

Rust 端可用 `Event::mouse_event`、`Event::pointer_event` 构造合成事件，显式传入类型名、坐标载荷与 `EventInit`。默认不冒泡、不可取消、不跨组合边界。平台产生的事件继续由 `Event::new` 校验类型和标志。合成鼠标或指针 click 经过 Router::dispatch_event 时，复选框和单选组在捕获前预激活。取消时恢复原状态并同步返回 false，未取消且值变化时先发送 input、change 再返回。禁用控件仍可接收显式派发，用户点击与元素 click() 继续检查禁用边界。同名 CustomEvent 不激活控件。

正常返回和 panic 展开都清理当前目标、阶段、被动监听状态及两种停止传播标志。事件保留最近一次有效派发的目标和取消结果。回归覆盖 101 层路径，逐个核对索引、节点 ID 与挂载键列长度。

`cargo test --locked --offline -p ruvue-runtime --test event_target --test standard_events` 覆盖以上路径。该测试不覆盖工作线程中持有可变 State 时的回调嵌套。工作线程的嵌套派发另见 `cargo test --locked --offline -p ruvue-runtime --lib worker::` 和 [Rust 可变监听器的派发边界](events-standard.zh-CN.md#rust-可变监听器的派发边界)。

## Rufluent 首批迁移合同

- RText 具名排版入口共享一个实现，直接转发默认插槽。RButton 的原生 click 由单根 button 透传。除非组件确实声明并发送 click，否则不消费该监听。禁止额外合成点击。disabled 处理在框架层完成。
- 输入控件使用原生 input 通知编辑，使用原生 change 通知提交。v-model 使用 update:modelValue。组件可另行声明自定义事件并同步转发原始 InputEvent 和数据，原始 type 仍为 input。禁止把失焦 change 提前冒充 input，禁止在原始事件结束后构造可取消副本。
- Rust 组件声明的事件优先于根节点监听透传。首个参数为同步转发的 DOM 事件时，.prevent 和 .stop 在父级处理函数执行前作用于原始事件。组件未发送时不执行修饰符，也不消耗 .once。仅含业务数据的事件不接受这两个修饰符。
- 模板可用 @keyup.space="!$event.defaultPrevented && $event.currentTarget.click()" 显式激活当前元素。祖先已取消本次键盘事件时跳过。该模板操作不改变原生链接的默认键盘行为。TemplateDispatch 验证取消与放行两条路径，放行时在原 Worker 内同步派发不受信任的 PointerEvent，pointerId 为 -1。DispatchChoice 另验收复选框的预激活、取消回滚、input 与 change 顺序以及模型更新。DispatchRadio 对照同组两个选项在监听期间及取消后的选中状态，重复选择当前项时只派发 click。浏览器对照在组件挂载完成后执行，避开 Vue 同毫秒注册监听时的时间戳过滤。合成表单提交与链接导航仍需独立验收。
- 普通文本输入框依次键入 A、B 时，原生 input 各派发一次，target.value 依次为 A、AB。失焦提交时原生 change 只派发一次。下文 ControlledField 等显式声明 Change 的组件夹具用于验证自定义参数转发。组件作者应避免用该名称覆盖原生 change。只读无文本修改通知，程序赋值不伪造输入，IME 合成及 .lazy 独立验证。原生 input 不可取消，阻止可取消的 beforeinput 后不得写入或发 input。复选框先预激活，click 取消回滚。组件声明 emits 的监听从透传属性排除，未声明监听按 Vue 单根与多根规则处理。

## 监听、生命周期和实现限制

### 组件迁移入口

对照 [LiveField](../tools/events/LiveField.rv) 和 [LiveParent](../tools/events/LiveParent.rv)。组件在 beforeinput 同步转发 Editing(InputEvent)，父级可以阻止 X。真实 input 发生后转发 Change(InputEvent, String)，父级读取 A、AB 和原生 currentTarget。第二参数为字符串，尚无任意结构体跨包 ABI。组件 change 不会改写原生 type，也不会触发第二轮 DOM 冒泡。跨包元数据 rustAbi.eventObjects 中 change 对应 [0, "InputEvent"]，下标从零开始。

普通按钮可用 @click="save" 与 fn save(&mut self, e: PointerEvent)。无参数调用写 @click="save()"。在监听返回前完成控制操作。后续任务显式保留 e.snapshot() 返回的可选快照，不能继续控制原事件。不要在同步处理器中等待下一帧。

### 生命周期和线程

Rust 运行时可用 `Router::add_event_listener_with_signal` 将多个监听器关联到同一个信号。
`AbortController::abort()` 先移除整组注册，再释放回调。即使回调捕获的资源在
`Drop` 中再次派发事件，也不会调用该组的其他监听器。已在执行的回调可以继续完成。
这一约定由 [事件目标测试](../crates/ruvue-runtime/tests/event_target.rs) 覆盖。

- Router 负责事件身份、逻辑路径、监听快照、取消与信号移除。CustomEvent 的 detail 在本线程保留原类型。模板 Rust 类型表由编译器统一输出，包含 15 种接口。事件目标只公开派发时可读取的字段和元素身份，不提供任意 DOM 树修改。
- UI 线程构造监听帧，Worker 在同步作用域中借用组件状态，返回控制结果后再执行下一监听与默认动作。作用域退出清空 currentTarget、阶段和路径。对重新挂载的组件校验已发布代次。Router 支持不同事件同步嵌套。Rust 类型化监听只允许栈顶事件转发，重复进入任一活动事件会返回 Busy。内层正常结束、返回错误或 panic 展开时均恢复外层，取消状态彼此独立。只有 Worker 入口帧可以用目标引用解析宿主元素，嵌套 Router 不借用外层文档。监听请求发出后，所有通往同一 Worker 的端口共享等待状态。该 Worker 的文档查询中再次同步调用它会返回 Busy。其他空闲 Worker 仍可同步处理并取消事件。调用 `WebElement::click` 或 `Tasks::dispatch_event` 时，组件动作返回后先交还借用，工作线程只在此时接受嵌套监听。内层处理完成后恢复外层的事件帧、文档通道和输入来源，执行续调，再对外返回 Done。详见 [Rust 可变监听器的派发边界](events-standard.zh-CN.md#rust-可变监听器的派发边界)。组件转发沿用当前事件，不把原生句柄或借用跨线程发送。更新表单条目和自定义复制内容分别由同步返回值提交。生成的 DragEvent 在 dragstart 可写，dragover 只读类型并可协商操作，drop 可读字符串。原生文件路径不跨线程。
完整浏览器原型链、任意异步回调均未据此验收。
- 主要成本来自同步等待和深路径复制。每个需要同步决策的生成监听有一次往返，用户代码阻塞会拖慢 UI。后续优化应先测连续 pointermove 与 wheel 的排队长尾，再考虑复用不可变路径。不得为了批处理跨越监听移除、立即停止、取消或默认动作边界。

### 输入捕获期间的刷新时机

用 `tools/events/capture_checkpoints.py --browser <Chrome>` 在 Vue 3.5.22
挂载同一份 `ReactiveCapture.rv`。每条路径使用独立页面。记录依次包含回调、
输入框的实时值和模型值，输出到 `target/event-matrix/capture-checkpoints.json`。

Chrome 159.0.8154.113 中，真实按键的捕获回调读到输入框为 a、模型为空。
捕获回调写入响应式日志后，Vue 的 updated 和微任务都在普通监听器之前执行，
输入框已被旧模型写回空值。普通监听器读到两个空值。
没有上述刷新，普通监听器读到输入框和模型均为 a。后者与同步宿主的顺序相符。
`component_emit.py --reactive-capture` 的真实键盘断言仍失败，保留该差异。
不能用合成事件通过来替代真实输入验收。

两个探针都保留捕获监听器对 log 的写入，另开页面只删除模板中的
`{{ log }}`。Chrome 159 的键盘对照中，捕获后的微任务仍先于普通监听器，
但微任务读到输入框 a、模型为空。随后模型更新，普通监听器读到两个 a。
退格触发删除 input，日志与 `modelinput.json` 的两个原断言一致。
这说明仅比较微任务先后不足以判定模型读值，还要核对捕获期间的写入是否
触发模板刷新。`capture_timing.py` 在原断言执行前另存
`capture-unrendered-<版本>.json`，同时保留原样例的失败退出码与记录。

### 验收

见[事件验收清单](../tools/events/README.md)。浏览器参考独立运行，原生行为由 Rust 宿主和事件测试验证。
