# DOM 事件与 Vue 组件通信

[事件参考](reference/events.zh-CN.md)列出当前支持范围。以下记载派发约束、跨宿主差异与测试条件。Rust 裸方法接收事件，在同步监听器内调用 `e.snapshot()` 可为异步任务保留当时的公共字段。监听结束后调用返回 `None`。快照记录取得时的取消状态，此后调用 `prevent_default()` 不会改写已有快照。匿名元素的 ID 可以相同，使用 `composed_path().current_index()` 区分当前位置。

[事件架构复审](architecture/events-review.zh-CN.md)

## 长期原则

Ruvue 内部自主选择 Rust 数据结构、借用、缓存和调度方式。外部以可观察的 Web 行为为准。优化必须保持事件顺序、传播、取消、模型可见时机、焦点和卸载语义。

CSS 负责视觉设计与布局。HTML 元素和属性承担功能，优先采用原生语义、表单、无障碍和默认行为。HTML、WHATWG DOM 及相关 Web 规范决定事件类型、传播、取消和时机。Vue 负责组件组织、模板、插槽、属性和监听器透传、双向绑定及组件独有事件。Rust Web API 承担复杂交互。对齐组件库的视觉和功能时，保留原始 DOM 事件。组件封装不得用同名自定义事件改变原生事件语义。

原生事件的唯一清单为 [ruvue-web::events](../crates/ruvue-web/src/events.rs)。查找事件使用 `Kind::parse("beforeinput")`，读取 `spec()` 获取接口、目标、冒泡、可取消和 composed 定义。`Conditional` 表示依实际上下文判断。字段从 `fields()` 和 `field_contract()` 读取。HTML 事件名保持原始大小写，Vue 的 @、v-on、修饰符及组件 emits 在绑定层解析。渲染器可用性由绑定层另行报告。新增原生事件须以对应 Web 规范为依据，并补齐真实触发和取消测试。

遵循 [DOM](https://dom.spec.whatwg.org/#events)、[HTML](https://html.spec.whatwg.org/multipage/interaction.html)、[UI Events](https://w3c.github.io/uievents/)、[Input Events](https://www.w3.org/TR/input-events-2/) 和 [Pointer Events](https://www.w3.org/TR/pointerevents3/)。[Vue 3](https://vuejs.org/guide/essentials/event-handling.html) 补充模板语法、[透传](https://vuejs.org/guide/components/attrs.html)、[组件事件](https://vuejs.org/guide/components/events.html)和[双向绑定](https://vuejs.org/guide/components/v-model.html)。React 合成事件只用于行为对照。控件库不得改变原生事件的类型、时序和取消资格。

Rust 是唯一语义内核。纯 Rust 不引入 VM，派发不经过 JSON，JS/TS 共用语义。Ruvis 提供设备、命中和默认动作。使用逻辑树，跳过布局匿名盒，保留真实 span 和组件根元素。UI 更新与事件执行分离，模型同步写入，合并渲染。热更新不得重复注册。没有能力时诊断，禁止静默退化、组件名特判和旧接口别名。

## 监听与命名

- HTML 原生事件名使用小写，例如 click、dblclick、beforeinput、input、change、keydown、focusin、pointerdown、compositionend、dragover、drop、submit、animationend。模板 v-on:click 与 @click 等价。HTML 的 onclick 内容属性不等于 Vue 方法绑定，不执行任意内联脚本。addEventListener 使用事件本名，区分大小写。
- @input="handle" 接收事件。@input="handle()" 不传参。@input="handle($event.target.value)" 传值。@click="select(item.id, $event)" 按表达式顺序传参。组件事件的裸方法接收全部发送参数，显式 $event 指首个参数。
- 支持 @[name]、v-on="listeners"。动态名变化卸载旧监听，null 移除。对象语法不解析修饰符。按 Vue 顺序应用 .stop、.prevent、.self、系统键、.exact、按键别名及鼠标键。区分 .prevent.self 和 .self.prevent。capture、once、passive 是安装选项，passive 不得取消。按触发实例跟踪 once。
- HTML/JS 保留 Web 拼写，Rust 方法和字段使用 snake_case。Vue 组件使用 PascalCase，模板参数和监听使用 kebab-case，Rust 枚举 Change、UpdateModelValue 分别对应 change、update:modelValue。禁止使用 click.native 或把组件所有同名事件再向根转发。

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

正常返回和 panic 展开都清理当前目标、阶段、被动监听状态及两种停止传播标志。事件保留最近一次有效派发的目标和取消结果。脚本投影按目标到根记录路径，索引按位置标识监听节点。回归覆盖 101 层路径，逐个核对索引、节点 ID 与挂载键列长度。

`cargo test --locked --offline -p ruvue-runtime --test event_target --test standard_events` 覆盖以上路径。该测试不覆盖工作线程中持有可变 State 时的回调嵌套。工作线程的嵌套派发另见 `cargo test --locked --offline -p ruvue-runtime --lib worker::` 和 [Rust 可变监听器的派发边界](events-standard.zh-CN.md#rust-可变监听器的派发边界)。

## Rufluent 首批迁移合同

- RText 具名排版入口共享一个实现，直接转发默认插槽。RButton 的原生 click 由单根 button 透传。除非组件确实声明并发送 click，否则不消费该监听。禁止额外合成点击。disabled 处理在框架层完成。
- 输入控件使用原生 input 通知编辑，使用原生 change 通知提交。v-model 使用 update:modelValue。组件可另行声明自定义事件并同步转发原始 InputEvent 和数据，原始 type 仍为 input。禁止把失焦 change 提前冒充 input，禁止在原始事件结束后构造可取消副本。
- Rust 组件声明的事件优先于根节点监听透传。首个参数为同步转发的 DOM 事件时，.prevent 和 .stop 在父级处理函数执行前作用于原始事件。组件未发送时不执行修饰符，也不消耗 .once。仅含业务数据的事件不接受这两个修饰符。
- 模板可用 @keyup.space="!$event.defaultPrevented && $event.currentTarget.click()" 显式激活当前元素。祖先已取消本次键盘事件时跳过。该模板操作不改变原生链接的默认键盘行为。脚本主动派发的 KeyboardEvent 也按相同守卫执行。TemplateDispatch 验证取消与放行两条路径，放行时在原 Worker 内同步派发不受信任的 PointerEvent，pointerId 为 -1。DispatchChoice 另验收复选框的预激活、取消回滚、input 与 change 顺序以及模型更新。DispatchRadio 对照同组两个选项在监听期间及取消后的选中状态，重复选择当前项时只派发 click。浏览器对照在组件挂载完成后执行，避开 Vue 同毫秒注册监听时的时间戳过滤。合成表单提交与链接导航仍需独立验收。
- 普通文本输入框依次键入 A、B 时，原生 input 各派发一次，target.value 依次为 A、AB。失焦提交时原生 change 只派发一次。下文 ControlledField 等显式声明 Change 的组件夹具用于验证自定义参数转发。组件作者应避免用该名称覆盖原生 change。只读无文本修改通知，程序赋值不伪造输入，IME 合成及 .lazy 独立验证。原生 input 不可取消，阻止可取消的 beforeinput 后不得写入或发 input。复选框先预激活，click 取消回滚。组件声明 emits 的监听从透传属性排除，未声明监听按 Vue 单根与多根规则处理。

## 监听、生命周期和实现限制

### 组件迁移入口

对照 [LiveField](../tools/events/LiveField.rv) 和 [LiveParent](../tools/events/LiveParent.rv)。组件在 beforeinput 同步转发 Editing(InputEvent)，父级可以阻止 X。真实 input 发生后转发 Change(InputEvent, String)，父级读取 A、AB 和原生 currentTarget。第二参数为字符串，尚无任意结构体跨包 ABI。组件 change 不会改写原生 type，也不会触发第二轮 DOM 冒泡。跨包元数据 rustAbi.eventObjects 中 change 对应 [0, "InputEvent"]，下标从零开始。

普通按钮可用 @click="save" 与 fn save(&mut self, e: PointerEvent)。无参数调用写 @click="save()"。脚本使用 event.preventDefault()，Rust 使用 e.prevent_default()。在监听返回前完成控制操作。后续任务显式保留 e.snapshot() 返回的可选快照，不能继续控制原事件。不要在同步处理器中等待下一帧。

### 生命周期和线程

Rust 运行时可用 `Router::add_event_listener_with_signal` 将多个监听器关联到同一个信号。
`AbortController::abort()` 先移除整组注册，再释放回调。即使回调捕获的资源在
`Drop` 中再次派发事件，也不会调用该组的其他监听器。已在执行的回调可以继续完成。
这一约定由 [事件目标测试](../crates/ruvue-runtime/tests/event_target.rs) 覆盖。

- Router 负责事件身份、逻辑路径、监听快照、取消与信号移除。CustomEvent 的 detail 在本线程保留原类型。模板 Rust 类型表由编译器统一输出，包含 15 种接口。事件目标只公开派发时可读取的字段和元素身份，不提供任意 DOM 树修改。
- UI 线程构造监听帧，Worker 在同步作用域中借用组件状态，返回控制结果后再执行下一监听与默认动作。作用域退出清空 currentTarget、阶段和路径。对重新挂载的组件校验已发布代次。Router 支持不同事件同步嵌套。Rust 类型化监听只允许栈顶事件转发，重复进入任一活动事件会返回 Busy。内层正常结束、返回错误或 panic 展开时均恢复外层，取消状态彼此独立。只有 Worker 入口帧可以用目标引用解析宿主元素，嵌套 Router 不借用外层文档。监听请求发出后，所有通往同一 Worker 的端口共享等待状态。该 Worker 的文档查询中再次同步调用它会返回 Busy。其他空闲 Worker 仍可同步处理并取消事件。调用 `WebElement::click` 或 `Tasks::dispatch_event` 时，组件动作返回后先交还借用，工作线程只在此时接受嵌套监听。内层处理完成后恢复外层的事件帧、文档通道和输入来源，执行续调，再对外返回 Done。详见 [Rust 可变监听器的派发边界](events-standard.zh-CN.md#rust-可变监听器的派发边界)。组件转发沿用当前事件，不把原生句柄或借用跨线程发送。更新表单条目和自定义复制内容分别由同步返回值提交。生成的 DragEvent 在 dragstart 可写，dragover 只读类型并可协商操作，drop 可读字符串。原生文件路径不跨线程。
- Rust 模型路径不依赖脚本 VM。脚本接收字段投影及限时有效的控制方法。同步控制已做双引擎验证。完整浏览器原型链、任意异步回调均未据此验收。同次派发的脚本回调共享事件和路径节点身份。受信标记未开放给脚本伪造。
- 主要成本来自同步等待和深路径复制。每个需要同步决策的生成监听有一次往返，用户代码阻塞会拖慢 UI。后续优化应先测连续 pointermove 与 wheel 的排队长尾，再考虑复用不可变路径。不得为了批处理跨越监听移除、立即停止、取消或默认动作边界。

### 输入捕获期间的刷新时机

用 `tools/events/capture_checkpoints.py --browser <Chrome>` 在 Vue 3.5.22
挂载同一份 `ReactiveCaptureJS.rv`。每条路径使用独立页面。记录依次包含回调、
输入框的实时值和模型值，输出到 `target/event-matrix/capture-checkpoints.json`。

Chrome 159.0.8154.113 中，真实按键的捕获回调读到输入框为 a、模型为空。
捕获回调写入响应式日志后，Vue 的 updated 和微任务都在普通监听器之前执行，
输入框已被旧模型写回空值。普通监听器读到两个空值。
在同一 JavaScript 调用栈中用 `dispatchEvent()` 发送输入事件时，两个监听器之间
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

### 性能与验收

本轮用 `tools/events/router_cost.py` 在 Windows 上固定逻辑处理器 2，交替运行四轮。
基线为本地 CLI 304 对应源码，候选共用元素与全局目标的传播步骤。
深度 32、32 个监听器下的 P50 如下。单位是每批 256 次派发的平均纳秒数，
表中取四轮中位数。原始样本和可执行文件哈希见本地
`target/rf-probe/compare305-final.json`。

|用例|基线|候选|
|---|---:|---:|
|click|2637|2849.5|
|click 嵌套派发|5461.5|5287|
|click 复选框激活|3036.5|2887.5|
|click 脚本参数准备|15443.5|15521.5|
|pointermove|2775|2956.5|
|wheel|2469.5|2346|

普通 click 和 pointermove 的中位数升高，wheel 与复选框激活降低。
该测试只计 Rust 路由和所选参数准备，不覆盖 VM 调用、跨线程等待或绘制。
另做六轮普通派发对照，给两个路径函数加内联提示后，各事件的耗时变化方向不一致，
未保留该改动。

第二次对照在相同基线上加入捕获阶段优化。路径快照仅跳过首个可能执行的
捕获回调之前的空步骤。多监听器节点保守处理，已分配全局监听表且路径可达文档
时保留全程捕获。首个回调之后仍逐步查询，保证本次派发中新注册的后续监听可见。

固定逻辑处理器 2，每用例交替执行四轮。下列是深度 32、共 32 个监听器时
每批 256 次派发平均耗时的分位数，分别取四轮中位数。测量期间有其他编译任务。
原始样本见本地 `target/rf-probe/compare307-final.json`。

|用例|基线 P50 / P95 ns|优化后 P50 / P95 ns|
|---|---:|---:|
|pointermove/plain|3480 / 5291.5|2819.5 / 4181.5|
|pointermove/nested|6330 / 9146.5|4789 / 6791.5|
|pointermove/script-path|20947 / 37663|27164 / 46863|
|wheel/plain|3610 / 4587.5|2979 / 3470.5|
|wheel/nested|6046 / 8794|4404 / 4966|
|wheel/script-path|22610 / 37233|25087 / 36661.5|
|click/plain|3731 / 4877|2981 / 3616.5|
|click/nested|7475.5 / 9310.5|5658.5 / 6970.5|
|click/checkbox|5023.5 / 5902.5|4350 / 5655|
|click/script-path|33292 / 41320|33515.5 / 46242.5|

普通派发与嵌套派发在这一配置的 P50 和 P95 均降低。脚本参数准备的
pointermove P50 从 20947 增至 27164 ns。深度 32、64 个监听器时，
普通 pointermove P50 从 4373 增至 4598 ns。混合捕获与冒泡、脚本路径和
并行编译的影响需分开评估，不能据此宣称全场景提速。

离开文档的子树在卸载前仍可能派发动画取消事件。原实现为每个脚本监听器
重新编码元素 ID 和挂载实例。现将文档连接标记与路径列一起缓存在这次派发内。
监听器改写元素身份后，下一次投影按修订号重新生成两列。嵌套派发拥有独立缓存。

`tools/events/router_cost.py` 用同一份新增基准对照优化前后两版，
参数为 `--mode script-path --mode detached --runs 4 --cpu 2`。
表中为 Windows Release 32 层、64 个监听器，批大小 256，四轮中位数。
本地 `target/rf-probe/compare312.json` 保存样本和二进制文件哈希。

|事件及路径|原 P50 / P95 ns|新 P50 / P95 ns|
|---|---:|---:|
|pointermove/script-path|34699 / 39952.5|34508.5 / 61378|
|pointermove/detached|225676 / 337192|32481.5 / 48269|
|wheel/script-path|33513 / 55324.5|31762 / 42781.5|
|wheel/detached|218451 / 260012|33222 / 51177|
|click/script-path|33739 / 55194.5|32921.5 / 52901.5|
|click/detached|254648 / 361955|33243 / 41979|

断开路径三项分位数均下降。连接路径的 pointermove 在 64 个监听器下 P95 上升，
32 个监听器时 P50 从 18729.5 增至 19496.5 ns。期间存在并行编译。
该测量不含 VM 执行、绘制或节点卸载，不能外推整帧时延。

同一候选用 `tools/events/allocations.py --offline` 跑了 25 组，每组 1000 次激活。
深度 1 和 32 的已测组合均无堆分配。深度 33 每条派发路径分配一次 512 字节，
深度 96 另有一次扩容，累计 1024 字节。激活后附带 input 和 change 的组合
会构造三条路径。此处只计已挂载 Rust 路由，不含脚本桥接或挂载。
本地日志为 `target/rf-probe/alloc310.log`。

`GlobalPhase`、`Dispatch` 和 `LocalTargets` 在 JS 与 TS、QuickJS 与 V8、
共享与编译宿主共 24 组 184 步通过。见本地 `target/rf-probe/reg310.log`。
该矩阵不含桌面系统输入。

### 派发路径专项复核

直接派发到 Window 时，路径只有 Window。直接派发到 Document 时，普通事件的
路径为 Document、Window，精确小写的 `load` 只经过 Document。Rust 路由的
`listens_on_path` 查询必须遵守相同的边界，避免把 Document 监听器算进 Window。

`direct_environment_dispatch_visits_each_target_once`、`GlobalPhase` 和
`tools/events/target_browser.py` 核对嵌套派发。外层先经历 Window 捕获和
Document 目标监听。内层 Window 目标的两组监听器都处于目标阶段，返回后外层
仍以 Document 为当前目标。外层取消不阻止 Window 冒泡，只有外层派发返回 false。
该用例验证路由和脚本环境对象，不涵盖持有可变组件状态的 Rust 工作线程回调。


- `DetachedPath` 在 50 ms 卸载有动画的子树。Chrome 159 的原生页面与 Vue 3.5.22
  都观察到 `Log101!`。cli312 的两个 Rust 宿主与八个脚本组合共 60 步通过。
  同版重挂、全局阶段、平台监听、主动派发和独立目标共 40 组 448 步通过。
- cli313 将独立 Document 与平台投影使用的 Window 边界条件纳入 Rust 清单。
  增补大小写对照后，`GlobalPhase`、`LocalTargets`、`PlatformListener`、
  `Dispatch` 在八个脚本组合共 32 组 296 步通过。Chrome 原生与 Vue 各 11 步通过。
  上述两版结果有重叠，不合计为不同用例。日志见本地 `target/rf-probe`
  下的 `detached312.log`、`reg312.log`、`reg313.log` 和 `phase313.log`。
- Release 单线程专项见 `timing313.log`。一万节点下更新、反向重排和按 ID 查询的
  P50 / P95 分别为 179800 / 203500、1350200 / 1452200、137 / 273 ns。
  此处只计监听文档的局部操作。每批 1000 次事件的 Rust 派发平均耗时
  P50 / P95 为 690 / 1005 ns。测试期间另有联编工作。
- 仍保留键盘输入捕获期间 Vue 刷新、模拟缩放滚量、submit 的 composed 标志和
  延迟伪元素动画取消时间的四项浏览器差异。详见 `chrome310-*.log`。
  Web 核心检查不含物理桌面输入，不能据此判定桌面验收完成。

当前 Rust 路由可用 `cargo run --release --locked -p ruvue-runtime --example event_cost` 复测。默认 Click 路径预热 20 组，随后取 200 组，每组 256 次。与工作区测试并行时，深度 1 单监听器每次平均耗时的 P50 / P95 / P99 为 215 / 221 / 252 纳秒，深度 32、32 个监听器为 3678 / 5376 / 6295 纳秒。记录见本地 `target/rf-probe/cost257.log`。此配置不经过脚本 VM、跨线程投递或渲染。

下表为早期独立测量，取 101 组，每组 100 次的平均耗时，单位为纳秒。机器同时有构建任务。两次测量的配置不同，不能直接计算提速比例。表中分位数不代表单次延迟或端到端帧率。

|路径深度|无监听 P50 / P95|同步 Worker P50 / P95|
|---|---|---|
|1|145 / 163|11490 / 14038|
|32|1729 / 1841|16882 / 20192|

独立分配探针每组 1000 次。深度 1 的无监听、本地监听、嵌套、创建活事件帧分别为 1、1、4、3 次分配，32、32、72、101 字节。深度 32 分别为 256、256、520、2309 字节，含路径扩容。此探针不含 Worker、VM、布局或绘制。日志目录为本地忽略区 target/rf-probe，perf8.log 与 alloc.log 为本轮开发中测量，未经独占硬件复测。

- matrix8.log 包含 8 个场景、80 个宿主组合、860 步。覆盖 Rust 动态与静态、JS 和 TS 分别配 QuickJS 和 V8 的共享及编译宿主。补齐表单和剪贴板接口后，matrix12.log 重新验证 LiveControl 十条路径。library12.log 验证独立 Cargo 包 30 步及活事件双宿主各 5 步，包含导出类型断言。原生适配器联验 18 项通过，未写系统剪贴板。
- Chrome 159 独立探针 30/33 通过。保留 submit.composed、模拟 DPR 1.25 的滚轮位移、伪元素动画取消时间三个差异。滚轮使用进程缩放的附加对照通过，不能替代模拟缩放原结果。Vue 3.5.22 组件发射对照通过。Rufluent 当时暂停，早期对照不能计为新接口消费验收。
- 复跑时先构建 ruvue-cli，将 RUVIS_PATH 指向本地 Ruvis 的 crates/ruvis。使用 tools/events/matrix.py 的 --case LiveControl 和 tools/check-rust-library.py 的 --composition。其余浏览器与原生步骤见 [事件测试说明](../tools/events/README.md)。

### 独立事件目标

JS 和 TS 可通过 `const bus = new document.defaultView.EventTarget()` 创建没有父节点的目标。它与元素共用事件身份、取消和派发状态。独立目标没有原生控件的默认动作。组件通信仍使用 Vue 的 emit 契约。

在同一脚本工作线程内，父组件可以通过 `CustomEvent.detail` 保留子组件创建的目标。子组件卸载时清理其作用域内已有的注册。父组件仍可在该目标上派发、添加新监听器和使用 `AbortSignal` 解除注册。重新挂载的新组件有自己的目标，旧引用不会指向新实例。

监听器同步抛错时，派发继续执行后续回调。用 `takeWebError()` 读取宿主最近一次错误可得到 `callbackException`，再次读取返回 `null`。监听器抛错本身不会取消事件，派发返回值取决于事件的取消状态。浏览器对照通过 window 的 error 事件观察异常。

`EventBus` 前四步覆盖对象监听、取消订阅、被动监听、同一事件递归派发保护、跨目标再次派发及取消状态保留。第五、六步按 [DOM 派发算法](https://dom.spec.whatwg.org/#concept-event-dispatch) 分别进入捕获和非捕获阶段，阶段开始时复制监听器列表，派发结束时清除传播阻止标志。

Chrome 159 在独立目标上的第六步记录为 `BA/BL`，Ruvue 为 `ABL/BLS`。A 是捕获回调，B 是先注册的非捕获回调，L 是 A 新增的非捕获回调，斜线隔开两次派发。S 表示另一事件在立即停止传播后复用，第二次能再次调用监听器。Chrome 同一版本的离线 div 在前两次派发得到 `ABL/BL`。独立目标的浏览器对照保留失败。

第七、八步检查无父节点的目标。一次性捕获监听器 A 调用 `stopPropagation()` 后，同一阶段的捕获监听器 B 仍执行，普通监听器 C 应跳过。再次派发同一个事件时，传播标志已清除，B 和 C 均应执行。[场景断言](../tools/events/eventbus.json)要求 `AB/BC`。Chrome 159 的独立 EventTarget 在 HTML 和 Vue 3.5.22 下均记录 `ABC/BC`。这两组浏览器差异分别保留。

### 全局监听与滚动

按 [DOM 默认 passive 规则](https://dom.spec.whatwg.org/#default-passive-value)，脚本宿主的 Document 和 Window 对 wheel、mousewheel、touchstart、touchmove 在省略 passive 或传入 undefined 时使用被动监听。显式 false 允许取消可取消事件。普通元素的监听器默认允许取消。重复注册同一类型、回调及捕获标志保留第一次注册的选项，移除无需匹配 passive。

Rust 的 `Tasks::listen_document` 与脚本 Document 从同一份 `eventContract.defaultPassiveTypes` 读取默认规则。
当前 Rust 类型化事件中只有 wheel 命中该列表。若需阻止默认滚动，请显式注册
`tasks.listen_document_with_passive("scroll_guard", "wheel", true, false, "guard")`。
第三个参数选择捕获阶段，第四个参数指定被动监听。任务按键替换的规则不变。

用 `tools/events/platform_listener.py --browser <chrome> --passive-defaults` 和 `tools/events/matrix.py <cli> <renderer> --case PassiveDefaults` 比较。四种事件均验证合成派发。滚轮另用输入路径验证，首次滚动到 28，第二次取消后仍为 28。该用例没有验证物理触屏或独立的 HTML 根元素和 body。

### 受控组件补验

[ControlledField](../tools/events/ControlledField.rv) 使用 Models.model_value 和独立的 Change(InputEvent, Data)。Rust 的 Data 包含 edited 和 value，JS 和 TS 示例的第二个参数为字符串。[父级](../tools/events/ControlledParent.rv) 通过 v-model 接收值，@change 接收该次编辑的事件与数据，外层 div 的 @change 只监听失焦提交。监听不需要编译时看到组件内部的 input。JS 及 TS 共用此事件顺序。TS 使用 defineEmits 的命名元组，运行时核对活动对象与接口。仅有 type 字段的对象无法通过。启用组件跟踪时活动事件参数只记录类型。含密码框的模板还会隐藏整个文档的事件参数值与行键。测试操作和应用自行显示的文本仍需使用合成数据。

运行 matrix.py 的 --case ControlledParent，cparent2.log 共 10 路 90 步，另两项伪造事件负例通过。library14.log 包含跨包 30 步、原事件取消双宿主各 5 步、受控输入双宿主各 9 步。workspace17.log 共 552 通过、51 忽略，clippy17.log 严格检查通过。

Rufluent 暂停期间，另在 target/rf-probe/consumer17 测试其源码副本。原 RInput.rv 摘要前缀 40d188a1，RButton.rv 为 c4de8cc8。副本只调整导入及事件接口，用 Change(InputEvent, String) 和裸 @input 转发，消费端使用 Event 和当前元素引用。Model 在 rust-view、static-rust 各 9 步通过，Events 沿用 Rufluent examples/events/test.json 原断言各 13 步通过。没有改动 Rufluent 源码，正式组件包及其 Gallery 的新接口迁移仍需在恢复后验收。

### 动态监听与浏览器基准

子组件的 v-on:[name] 与 @[name] 按组件实例解析 name。脚本根据触发的原生类型校验转发接口。TS 的 as 断言在生成脚本中去除，不会改变运行时校验。对照 [TypedRelayTS](../tools/events/TypedRelayTS.rv)、[RelayTS](../tools/events/RelayTS.rv) 及 [Vue 探针](../tools/events/relay.py)。

Chrome 159.0.8154.113 与 Vue 3.5.22 运行 relay.py，确认原事件对象身份、同步模型、拦截 X 后 A→AB、失焦 change 一次及 click→pointerdown 动态切换。TS 5.9.3 对 68 类事件共 1413 项字段检查通过。热更新 ordinary、contents、reparent 三项原断言通过。证据为 target/rf-probe 下的 vue19.log、ts19.log、hot19.log。三项浏览器差异仍按原标准独立保留，submit 继续采用 HTML 默认 composed，动画取消时间继续按活动时间计算，滚轮的模拟缩放与进程缩放分开记录。

### 活动数据与对象身份

- [LiveDrag](../tools/events/LiveDrag.rv) 复用 data.json 的原始期望。Rust 用 set_data、clear_data、set_effect_allowed、set_drop_effect。JS/TS 用 dataTransfer 的对应方法与属性。start 阶段可改数据。目标只在 drop 期间可读取字符串，受保护时仅提供格式。回调结束后旧对象不能访问后续操作。写回保留原生文件，不向脚本或工作线程传递文件路径。
- [LiveStores](../tools/events/LiveStores.rv) 覆盖纯文本 copy 自定义写入、paste 读取与取消、表单同名条目的增删改及后续祖先监听。只用隔离剪贴板。FormData 支持有序字符串，不支持文件上传。JS 监听结束后不能通过保留的数据对象改写已提交的表单。
- 脚本事件按内核事件标识复用，路径数组每次返回新副本，节点身份稳定。新派发检查上一次对象的 currentTarget 为 null、eventPhase 为 0、composedPath() 为空。同一次派发的不同阶段不应检查上一次回调已失效，必须检查当前对象与首阶段相同。浏览器探针 relay.py 以两次原生点击记录这两组条件。WeakRef 可用时只保留弱引用，其余环境最多缓存上一个事件直至下次派发或 Worker 释放。
- 原始验收文件 drag20.log 覆盖 LiveDrag 和 Data，20 路 300 步。stores21.log 覆盖 LiveStores、FormData、Clipboard，30 路 400 步。事件内核测试 transfer_permissions_follow_dispatch_not_retained_handles 检查旧句柄失效、格式可见性及文件路径保护。


### 结构化组件参数与联合验收

[ControlledField](../tools/events/ControlledField.rv) 与 [ControlledParent](../tools/events/ControlledParent.rv) 演示跨包约定。第一项传递正在派发的 InputEvent，第二项是本地声明、字段均为标量的具名 Rust 结构体。父级裸方法使用同名同类型字段，结构体类型名和字段声明顺序可以不同。编译器按字段名排序，公开 rustAbi.eventRecords 并在调用前重建接收端类型。事件保留本次同步作用域，数据字段走已有标量通道。暂不支持嵌套、外部定义的结构体或向脚本端自动转换此 Rust 记录。

- 子组件声明 change，祖先监听原生 change。未声明的 beforeinput 和 input 透传到组件根，target 保持真实输入框，currentTarget 指向根。组件先在内层 input 上发出 change，外层才收到冒泡 input。两次有效输入的记录为 CICI。同一节点上先注册 DOM 监听再由框架通知的参考页顺序不同。
- cli27 与 Ruvis 本地 f6d12d4 在 Rufluent examples/events 的 45 步全部通过，包括两次取消 X、A 和 AB、重复离焦、拒绝 Basex 与 Basey 后回到 Base。Ruvis 侧同源副本在明暗和 1×、2× 各通过 45 步及 6 步禁用检查。跨包结构化记录在 rust-view 与 static-rust 各通过 10 步，Rust 不启用 JS VM。见 target/rf-probe/rf45.json、library27.log。旧版 13 步副本仅作历史对照。
- RInput 明暗与两档倍率在原视觉阈值下各通过 374 步，布局偏差为零，仍有文字和角部像素差异。见 target/rf-probe/inputs23/target/rust/inputs-cruqqdyc/report.json。该次输入矩阵早于结构化参数变更。
- 用户监听读取选择控件时，input 仍看到旧模型，change 的模型处理先于用户冒泡监听，捕获阶段和停止传播独立验证。表单重置保留恢复默认值的判定。
- 同一宿主的同步监听可通过专用回复通道查询 document.getElementById、注册和读取布局观察器，避免 UI 等待监听时再次排队等待 UI。UI 线程通过逻辑树处理 ID、选择器、父子和兄弟查询，观察器复用同一资源限额。需要重新借用 Scene 的操作在该回调内报告 CallbackException，不承诺任意 Web API 可重入。每次投影按挂载顺序刷新逻辑节点，键、顺序、数量和 ID 均不变时复用索引。重复 ID 取首个。此路径的额外分配未计入早期微基准。
- `<input type="checkbox" role="switch">` 的事件目标类型保持 checkbox，无障碍角色为 Switch。cli78 的 SwitchInput 跨 Rust、TS 和 JS 共 10 条路径、120 步通过。cli79 在 native-indicator=1 候选 5672940 上验证两种角色的 16×16 原生指示器，选中、未选中在 1/1.25/2× 分别逐像素一致，appearance:none 保留角色与选中状态。无该能力时 Switch 仍需作者绘制指示器。
- cli80 修复由 border 简写提供起点、border-color 提供终点的过渡。5672940 联验开关八组各 317 步，几何偏差及色样超限为零，仍有 344 项像素区域超限。同源切到 b74e874 后降至 318 项，不能算视觉通过。两个 Rust 宿主独立测试线性 200ms 往返，中点、透明终点、返回中点、黑色终点 RGB 各通道依次为 127、255、127、0，transitionend 各触发两次。未修改参考或容差。
- 本轮 Release 探针按 100 次同步派发的批均值统计，深度 1/32 无监听 P50 为 372/3183 ns，P95 为 386/3628 ns，有一次同步 Worker 调用时 P50 为 1789/19381 ns，P95 为 20439/23824 ns。万节点监听文档按 ID 查询 P50/P95 为 123/168 ns，末项选择器为 537080/597140 ns。测试期间有并发编译，仅作定位依据。选择控件值未变时避免重新分配，布局观察记录仅在实际取出时装箱。应用不能把复杂选择器查询成本当作直接引用成本。
- 原生 radio 支持 `:name`、`:value`、`:checked` 与父级 `@change`。有名选项按实际表单所有者和非空名称分组，未具名的受控选项独立。方向键经焦点和可取消的 click 激活，受控拒绝后允许空格重试。事件目标为原生选择控件时，Rust 可用 `e.target().r#type == Some("radio")`，JS/TS 用 `e.target.type === "radio"`。该字段目前仅标识原生 checkbox 和 radio，不能据此推断其他控件类型。cli76 独立跨包场景 21 步及四档各 268 步通过。
- cli74 与渲染器 ca53bc2 通过 border-paint=1 对 CSS 边框启用独立绘制。四档各 183 步复测通过，圆形指示器仍存在门槛内像素差异。隐藏控件的原生外观注册由渲染器修复，浅色 1× Gallery 132 步通过。
- 原生 checkbox 的 `:checked` 可以独立于 `v-model` 绑定。控件自带激活行为，无须额外声明 `@click`。布局投影保留 `:required` 的布尔类型。cli72 与本地渲染器 0ab74cf 独立复测跨包场景 23/23，覆盖具名模型、受控拒绝、父级取消和 change 冒泡。组件库另测四档各 113 步，308 次几何检查零偏差，浅色 1× 圆形指示器仍有 7 处视觉超限。
- Observe 与 IntersectScroll 已迁移到 document 元素查询、布局订阅和 WebSource::Layout。cli69 与 0ab74cf 两组各 10 条路径共 200 步验证，原场景 JSON 保留。内容宽度 90→110，设备像素宽度随比例变为 220，隐藏和恢复各交付一次。显式滚动根的 10% 水平外扩按根宽计算，交集依次为 25%、50%、100%。

### 最终候选复核

cli29 复跑 Rufluent 的 45 步通过，工作区 553 通过、51 忽略、0 失败。严格 Clippy、格式、241 份生成文档通过。分阶段回归包含 Choice 和 ResetChoice 共 20 路、Radio 和三组 Select 共 40 路、Intersect 共 10 路。对应文件为 target/rf-probe 下的 rf45final.json、workspace29.log、clippy29.log、docs29.log、choice25.log、select26.log、intersect28.log。这些是逐项修复时的验证，不能把早期 shared20.log 的 48 个失败项统计为一次全绿执行。

### 事件定义与组合监听

`ruvue-web/src/events.rs` 按事件名定义接口、目标、冒泡、取消和 composed。实施批次只用于项目计划。宿主能力由 `ruvue-view/src/event_binding.rs` 按事件种类匹配，CLI 读取同一份要求。

Rust 原生监听可以在一个表达式中按顺序写至多 16 个显式调用，例如 `@click="tap(); forward($event); toggle($event)"`。整条链共用一次派发，首个调用无参数也要保留后续调用的事件。父级在 forward 中同步取消默认动作后，toggle 仍会执行，由它读取 `default_prevented()` 决定是否切换。ToggleRelay 的 9 步在 cli39 的 rust-view 和 static-rust 均通过。PressRelay 区分缺省值和显式 false。独立裸属性试验中，只有 `:checked="false"` 且没有更新监听时，初始为 false，点击后本地变为 true。由父组件控制取值时应同时提供值和更新监听。

多行编辑器中 Enter 对应 `insertLineBreak`，data 为 null。CancelEdit 和 CancelMove 分别要求 Ruvis 的 composition-start 和 drag-move-preview。cli38 与 Ruvis b98140d 在两种 Rust 宿主及 JS、TS 各两引擎两宿主均通过，记录在 target/rf-probe 的 event38.log 和 scr38.log。这些离屏检查未覆盖系统输入法候选窗和跨窗物理拖动。

### 显式模型与透传

可将标量 Props 与同类型的更新事件配对，如 `Props.checked: Option<bool>` 和 `Emit::UpdateChecked(bool)`。父级 `v-model:checked="flag"` 将提案先写入 flag，再调用显式 `@update:checked`。只传 `:checked="false"` 时，发出更新不会改写属性。组件可在属性缺省时维护自身状态。测试 `ExplicitRelay` 在两种 Rust 宿主各 14 步通过，覆盖缺省、显式 false、父级赋值、观察顺序和点击取消。

组件根的透传 input 监听在编译输入框之前就参与模型路由。目标阶段写入文本，随后父级冒泡监听读到新值。组件无需声明额外 change 事件。cli41 与 Ruvis 88f3618 在 Rufluent examples/events 明暗两主题和 1×、2× 各 69 步通过，与 events-web-OgXkUm 四档各 17 项对照通过。FallthroughParent 双宿主各 9 步通过。

### 逻辑树查询和索引维护

运行 `cargo test --release -p ruvue-runtime --test event_target measure_listener_document -- --ignored --nocapture`。同一进程下每项采 101 批，表内为每批单次平均耗时的 P50 / P95，单位 ns。刷新和逆序每批一次，ID 查询每批 1000 次，末项选择器每批 5 次。

|节点数|原序刷新|交替逆序|末项 ID|末项复合选择器|
|---:|---:|---:|---:|---:|
|32|400 / 400|4200 / 4900|99 / 103|1840 / 2160|
|1024|12300 / 12600|93200 / 98600|104 / 113|39660 / 40800|
|10000|125100 / 141500|1077400 / 1166400|108 / 113|462440 / 491220|

本机并行构建期间的 Release 样本，节点为同层按钮，选择器为 `button.row#id-N`。ID 索引查询开销稳定，扫描末项和整树刷新都随挂载量增长。高频已知 ID 查询宜复用索引。这里未测 Worker 通信、原生场景借用、布局或端到端延迟，无法据此比较两种宿主方案的总成本。

### 同步派发与受控编辑复核

逻辑树保存事件路径及查询所需的标签、ID、类和父子关系。工作线程执行已接收的 Web 操作时，UI 线程若再次向同一工作线程同步请求监听结果，会形成循环等待。宿主对该请求设置作用域标记，离开时恢复。仍需同步决定的重入报告 Busy。只有路径上单个目标监听、无后续传播和默认行为决策的终端通知才可保留事件帧按序入队，帧和输入文本计入队列字节预算。此优化不适用于任意监听、表单提交或 beforeinput。

cli52 配合本地渲染器 b98140d 通过 tools/web-seal.py。Controlled 先请求 Bob，脚本收到 Bob，控件恢复 Ada，QuickJS 和 V8 各 3 步。旧 cli46 在第 2 步失败，直接同步回调的中间试验产生循环等待，保留独立记录。该验证未覆盖后续组件编译改动。

重复插槽每次展开使用独立子树，在提供内容的组件作用域绑定事件，另行记录是否使用过插槽。未知插槽仍诊断。属性等值选择器以互斥组编码，保留空值或未知值的全零分支，不占用普通类查询位置。只裁除当前调用点不可达的只读字符串字面量取值，保留动态模型与行作用域。组合数量上限仍为 8192。

无名称的静态分隔线需要 unnamed-separator=1。原生语义树中空名称与未设置的 ID 引用分别检查。显式非空但无法解析的引用仍需有效后备名称。进度条的可选数值保留显式零，缺省值不应产生数值为零的虚假进度。

### 按钮角色与委托监听

原生 button 的动态 role 接受 button、menuitem、menuitemcheckbox 和 menuitemradio。后两种角色需要 aria-checked。Rust 派生值可返回 Option<bool>，普通项用 None，复选项和单选项分别按实际状态返回 Some(false) 或 Some(true)。切换回普通项时不再公开选中状态。角色决定无障碍语义，原生按钮仍负责键盘和指针激活，选中状态由应用绑定更新。

委托监听器可以通过事件路径定位按钮，用 getAttribute 读取当前已挂载的 name、value 和 role。Rust 对应 get_attribute。属性名按 ASCII 忽略大小写，空字符串与缺省分别返回 Some("") 和 None。读取的是 HTML 属性，不表示已经提交表单。仅成功提交的按钮参与表单数据构造。动态角色范围仅覆盖上述按钮角色，不承诺任意 ARIA 角色切换或动态属性选择器。

### Rust 组件通信中的集合和缺省值

Rust 组件之间允许用 Vec<String> 与 Vec<(String, String)> 表达有序字符串列表和有序字符串对。两者是不同的组件参数类型，即使列表为空也检查类型。Props、Inject 可使用 Option 区分缺省和空集合。直接向同类型的可选 prop 转发可选 prop 时，None 保持缺省，Some(false) 保持显式关闭。普通 HTML 属性仍按各自的绑定规则求值。

CollectionHost 示例将值经 Props 和 provide_groups 传入插槽中的子组件。子组件通过 Emit::Change(String, Vec<String>) 通知直接父组件，保留值的顺序、重复键和字符串内容。集合数据由 Rust 工作线程持有，RVUI 只保存类型与绑定。集合不编码到 HTML 属性。当前实现按值复制，适用于选项等小集合，未验证大列表性能或混合脚本组件透传。

### 同步事件的路径编码复测

单次派发中，事件路径固定，但节点 ID、挂载实例和存活状态可能改变。Rust Router 为脚本监听器复用本次派发的路径编码，每次投递更新当前元素索引。修改 ID、变更挂载实例或卸载节点会使缓存失效。嵌套派发使用独立缓存。取消标记、阶段和监听器列表仍逐次读取。

脚本适配器按事件对象和文档作用域缓存路径。第一次收到 Rust 生成的紧凑数组时解析完整路径；同一作用域的后续回调只读取第一个逗号之前的十进制索引。不同文档独立建立引用。每次仍使用当前的目标 ID 和事件字段，composedPath() 返回副本。回调结束时清空对外可见的路径和当前目标。运行 `node tools/events/path_cache.mjs` 验证解析次数和索引。

Windows Release，运行 `cargo build --locked --release -p ruvue-runtime --example event_cost`。保留修改前后两个可执行文件，用 `python tools/events/router_cost.py BEFORE AFTER OUTPUT.json` 交替执行三轮。每轮预热 20 批，记录 200 批，每批 256 次，以下是各轮批均值分位数的中位数，单位 ns。路径深度 32，每层两个监听器。嵌套组每个外部事件另发一次同类新事件，计入外部耗时。投影组含事件字段、路径编码及脚本参数构建，不含 VM、线程通信或绘制。测试期间存在并发构建，不能据此推断单帧延迟。

|事件|场景|修改前 P50 / P95|修改后 P50 / P95|
|---|---|---:|---:|
|pointermove|Rust 监听|3763 / 4159|3483 / 3979|
|pointermove|Rust 嵌套|7008 / 7328|7730 / 8214|
|pointermove|脚本字段与路径|205408 / 214422|27144 / 29021|
|wheel|Rust 监听|3179 / 3280|3271 / 3381|
|wheel|Rust 嵌套|6450 / 6850|6828 / 7201|
|wheel|脚本字段与路径|220982 / 338822|27559 / 28841|
|click|Rust 监听|3552 / 3681|3996 / 4444|
|click|Rust 嵌套|14041 / 20614|14359 / 27034|
|click|脚本字段与路径|252908 / 418757|33460 / 52300|

三类事件的深路径脚本投影均减少。纯 Rust 的 wheel、click 和三组嵌套派发中位数上升，需隔离复测。工作树证据 `target/rf-probe/compare159.json` 含二进制 SHA256、1/8/32 层与各密度的 P50、P95、P99。路径修改与嵌套顺序见 `projected_path_tracks_identity_edits_and_isolates_nested_dispatch`。

### Rust 路径分配复测

路径前 32 层使用当前派发的栈空间，超过时将完整路径移至堆上。32 是存储优化的分界，事件传播没有新增层数限制。测试 `nested_dispatch_preserves_short_and_deep_paths` 核对 1、31、32、33 和 96 层的完整路径及嵌套派发后的快照。

保留原始基准二进制，对比同时包含脚本路径缓存和栈上路径的新版本。Windows Release 使用 `python tools/events/router_cost.py BEFORE AFTER OUTPUT.json --cpu 8 --runs 8 --mode plain --mode nested` 固定逻辑核心，交替八轮。另一个逻辑核心同时运行脚本路径对照，仍有共享资源竞争。下表为 32 层、64 监听器的批均值分位数中位数，单位 ns。原始数据见 `target/rf-probe/plain161.json`。

|事件与场景|修改前 P50 / P95 / P99|修改后 P50 / P95 / P99|
|---|---:|---:|
|pointermove/plain|4012.5 / 4294.5 / 5276.5|3821.5 / 4150.0 / 4632.0|
|pointermove/nested|8157.5 / 8491.5 / 9551.5|7518.0 / 7780.0 / 8076.0|
|wheel/plain|3715.5 / 3816.0 / 3858.5|3337.0 / 3476.5 / 3730.0|
|wheel/nested|7493.5 / 7853.0 / 8129.5|7009.5 / 7181.5 / 7383.5|
|click/plain|4032.0 / 4198.0 / 4945.0|3873.0 / 4066.0 / 4212.5|
|click/nested|8148.0 / 8517.5 / 8777.0|7612.0 / 7814.0 / 7941.0|

这六组 Rust 样本的 P50 降低约 4%～10%。另在逻辑核心 4 上交替四轮，脚本路径投影 P50 分别为 pointermove 259535→30691.5 ns、wheel 249749.5→30771 ns、click 230297→31619 ns。该轮和工作区构建、菜单联验有重叠，保留数据于 `target/rf-probe/isolated161.json`。以上测量仅涉及 Router，不能推断包含 Worker 等待的完整输入延迟。

### 按下和释放的共同目标

当按下与释放命中不同节点时，`Router::common_target` 沿当前父链寻找最近的共同祖先。
两条父链各走完后交换起点，抵消深度差。分支已断开时不能跨过断点，已卸载的节点也不能成为目标。
此查询与正在派发的事件路径快照独立。

运行 `cargo run --locked --release -p ruvue-runtime --example event_cost -- --common-target`。
Windows Release 每组 200 批，每批 2000 次。共同父节点位于第 32 层时，同一目标、兄弟目标、
释放至根节点的 P50/P95 分别为 14/14、42/43、870/989 ns。另用 stats_alloc 交替测两版各两轮，
每轮 102000 次兄弟目标查询，原版每轮分配 510000 次，双指针版本两轮均为零。
测量期间另有宿主编译，数值仅覆盖查询，不含命中测试、事件回调与绘制。

### 脚本监听注册和移除

按 [DOM EventTarget](https://dom.spec.whatwg.org/#interface-eventtarget) 与 [Web IDL 字典转换](https://webidl.spec.whatwg.org/#es-dictionary)，脚本注册和移除监听均返回 `undefined`，类型声明为 `void`。不要依据返回值判断是否注册。元素监听支持函数、带 `handleEvent` 的对象和空回调。注册时依次转换 `capture`、`once`、`passive`、`signal`，移除时仅读取 `capture`。重复注册也先转换参数。主动派发返回的布尔值表示取消状态，不能作为是否存在监听器的判断。

运行 `python tools/events/dispatch_browser.py --browser <Chrome可执行文件>` 复用 DispatchJS 的处理器与场景。Chrome 159.0.8154.113 的原生 HTML 与 Vue 均连续两次得到 `Order CRTB`。DispatchJS 和 DispatchTS 在 QuickJS、V8 的共享与编译宿主分别运行相同断言。对象监听回调绑定、移除、嵌套派发、取消、重新派发和派发后路径清空均纳入本组。参数转换顺序与无效回调检查由 `tools/web-bindings.cjs` 单独覆盖。

### 逻辑路径与全局监听

已连接元素的路径从元素经逻辑祖先到 Document，通常以 Window 结束。
`load` 到 Document 为止。即使用 `bubbles: true` 构造事件，Window 也收不到它。
脱离文档的分支与在禁用控件处截断的用户点击均不追加全局目标。
真实指针产生的 mousedown 和 mouseup 也从当次目标沿路径传播，到达禁用的
HTML 控件前停止。命中禁用按钮本身时不派发这两个鼠标事件，命中其后代时仍向
边界内的节点派发。指针捕获生效时以捕获目标为准。截断不等于取消默认动作。
pointerdown、pointerup、pointercancel 以及脚本直接派发的事件仍走原有路径。
路径在派发开始时固定，监听列表在进入各阶段时读取，因此目标回调内首次注册的
Document 冒泡监听器可以参与当前派发。Rust 的监听查询和派发共用这条边界规则。

运行 `tools/events/target_browser.py` 对照两种冒泡设置。
`platform_listener.py --global-phase` 复用实际脚本，`matrix.py --case GlobalPhase`
分别验证 JS、TS 在 QuickJS 和 V8 的共享宿主和编译宿主中的表现。
`python -B tools/events/field_types.py - <CLI>` 使用 PATH 中的 tsc。也可以把 `-` 换成 TypeScript 的 `lib/tsc.js` 路径。
两种入口都将 CLI 的事件清单与文档逐字段比对，并对事件目录内的全部 TS setup 脚本和键盘示例做严格类型检查。
检查范围包括宿主声明、原生事件字段、全局监听器重载和组件 emit 参数。模板表达式与真实派发另由编译器和运行矩阵验证。
`PlatformListenerTS.rv` 仅在有意传入类型契约外的 Web IDL 参数时使用行级 `@ts-expect-error`。若声明意外允许这些参数，tsc 会报告未使用的指令。运行时仍需验证转换结果和异常。

### 非元素目标的脚本通知

元素、独立 EventTarget 与文档路径共用 Rust 的 `ruvue_web::events::propagation`。按目标到根的索引生成捕获、目标和冒泡步骤。脚本宿主预先生成独立目标、文档不冒泡和文档冒泡三种路径，CLI 在 `eventContract.localPropagation` 导出相同数据。文档路径的例外事件由 Rust 提供，见 `eventContract.documentOnlyEvent`。小写 `load` 在 Document 结束，区分大小写的自定义 `Load` 可以继续传播至 Window。监听器仍在进入相应阶段时取快照，保留脚本对象身份与嵌套派发状态。

窗口尺寸变化与信号取消派发 `Event`，窗口焦点变化派发 `FocusEvent`，媒体查询匹配变化派发 `MediaQueryListEvent`。文档的可见性通知使用 `Event`。组件时钟仍按宿主通知触发。每个目标上的捕获监听先执行，非捕获监听随后执行，两者的 `eventPhase` 都为 `AT_TARGET`。同一通知的监听共享对象，支持对象回调、按 capture 区分注册、移除、once、信号取消和立即停止。保留的引用在回调结束后可读 target，但 currentTarget 为 null、阶段为 NONE、路径为空。

- `tools/events/target_browser.py --browser <Chrome可执行文件>` 记录原生窗口 resize、媒体查询 change、信号 abort 的类型、来源、路径及派发结束后的状态。Chrome 159.0.8154.113 的原生 resize 在回调结束后仍保留窗口、阶段 2 和单项路径。Ruvue 对三者均执行 [DOM 派发清理](https://dom.spec.whatwg.org/#concept-event-dispatch)，该差异独立记录。
- `tools/events/matrix.py <CLI> <Ruvis> --case LocalTargets --case Dispatch` 复测 JS、TS，QuickJS、V8，共享及编译宿主。LocalTargets 通过两次实际视口变化检查 resize 和媒体事件，Dispatch 在取消信号上检查监听次序、回调身份及立即停止。文档可见性由 `tools/web-bindings.cjs` 的受控环境验证。
- 脚本主动派发支持元素、Document、Window 和 MediaQueryList。元素按 Rust 逻辑树传播后经 Document 到 Window，load 在 Document 截止。捕获按反向路径执行。LocalTargets 与 Dispatch 验证同一绑定作用域内的取消、重派发和路径清理。AbortSignal 支持主动派发，手动发送 abort 不会触发取消算法或改变 aborted。控制器取消后仍可重派发，监听按 once、显式移除和组件释放规则清理。ComponentPath 验证同一 Worker 中父子组件分别使用自身作用域的元素、Document 和 Window 引用，子组件在捕获期取消的默认动作对父组件冒泡回调可见。没有验证跨 Worker 的对象身份。
- 父组件调用子组件元素的 `click()` 时，内层事件完成派发后，外层监听器继续使用原来的目标、阶段、路径和取消状态。组件模板回调和选择控件模型更新都校验挂载版本。ChildChoice 对照父组件脚本点击与直接点击，复选框在 `input` 时已切换，组件模型在用户的 `change` 监听器运行前同步。
- GlobalPhase 验证平台点击经 Window、Document 捕获和反向冒泡。派发期间移除监听或中止信号立即生效，捕获时新增的冒泡监听可在本次冒泡执行。脱离文档的路径和被禁用控件截断的用户点击不触达全局监听。
- DialogOrigin 和 DialogReverse 验证初始模态对话框无前焦点时的顺序导航。支持 `tab-origin=1` 的宿主在关闭后保持空焦点，下一次 Tab 从逻辑树前一保留兄弟子树之后开始，反向时包含该子树。窗口根级对话框保留源码顺序。缺少前一保留兄弟时沿用宿主默认导航起点。
- DialogRole 验证同一 div 的绑定角色在 `dialog` 与 `alertdialog` 之间切换时，保留标题引用与内部按钮焦点。后者要求渲染器提供 `alert-dialog=1`。角色仅定义可访问语义，模态焦点限制和关闭策略由外层 dialog 管理。

支持 `scroll-navigation=1` 时，已挂载的可滚动子树保留离屏顺序焦点候选。焦点变化只在受裁剪的轴上尝试居中，并限制在可滚动范围内。手动滚动不重复居中。ScrollFocus 在两个 Rust 宿主与 Chrome 的正反向偏移均为 0、188、376、188、0。离屏的 inspect 保留 layoutBounds，绘制 bounds 为 null。assertFocused 按实际焦点判断，可见性与指针命中继续受裁剪限制。

### 事件路径上的元素与脚本点击

Rust 同步回调可以遍历 `event.composed_path()`，对借用的路径条目调用
`target.as_element()`。该引用按挂载实例解析，支持匿名元素和重复 ID。
离开回调或复制路径条目后，再调用此方法返回 `None`。JS 和 TS 中
`event.composedPath()` 的元素条目直接支持 `matches()` 和 `textContent`，
无需导入宿主模块。委托处理应在到达当前监听元素时停止向外匹配。

控件的 `disabled` 和 `getAttribute("disabled")` 反映 HTML 禁用属性。
仅指定 `aria-disabled="true"` 不会设置这两个值。当前支持的显式
`tabindex` 值为 `0` 和 `-1`，读取属性时保留字符串，未指定时返回空值。

脚本对已挂载的 HTML 控件调用 `element.click()`，同步派发不受信任的
`PointerEvent`，返回 `undefined`。HTML 禁用控件跳过派发。同一元素在本次
点击尚未结束时再次调用该方法无效。显式 `dispatchEvent()` 保留独立的
派发语义。复选框监听器能看到预先切换的选中状态，取消后回滚，成功后依次
通知 `input` 和 `change`。该测试未覆盖链接导航和表单提交的默认行为。
验收入口为 `tools/events/choice.py` 与矩阵中的 `PathElement`、`ElementClick`。

### Rust 组件的文档监听

在组件挂载时使用 `tasks.listen_document("outside", "click", true, "outside")`，
第三个参数选择捕获阶段。回调接收类型化活事件，可读取当前 Props、调用 Tasks 并返回
`Vec<Emit>`。同一组件中复用任务键会替换监听，`tasks.cancel("outside")` 主动移除，
卸载时自动释放。文档监听注册到路由的 Document 目标。捕获先于视图根，冒泡晚于视图根。
回调中的 `current_target()` 表示 Document，调用其 `as_element()` 返回 `None`。
已连接元素的 Rust 活事件路径在根元素之后包含 Document 和 Window，即使尚未注册文档监听。
使用 `is_document()` 和 `is_window()` 区分全局目标与匿名元素。两者随路由存续，不能挂到元素子树中。
小写 `load` 止于 Document。需要查找元素时请从 `target()` 或路径中的元素取得引用。

`click` 发送 `PointerEvent`。文档监听可声明 `PointerEvent`、`MouseEvent` 或
`Event`。同理，`wheel` 和 `drag` 的监听可以接收基类 `MouseEvent`。
反向收窄会在注册时失败。例如 `mousedown` 不保证提供 `PointerEvent`，
为它注册只接收 `PointerEvent` 的回调会保留同键原有监听。测试见 `DocumentCapture` 和 `DocumentChild`。

锚定弹层使用 `<dialog popover="manual" v-model="open">` 时，外点、失焦和 Escape
不会自行关闭。组件可在捕获阶段和面板的键盘监听器中发出关闭请求，只有所有者接受后
才改变绑定值。手动模式依赖 overlay-manual。弹层间距的动态绑定接受非负 px 字符串，
打开期间变更间距依赖 overlay-gap。

### 手动弹层的焦点和定位

下面的 Ruvue 定位和导航扩展需要对应的 Ruvis 能力。默认保留宿主的弹层导航位置。

```html
<dialog popover="manual" v-model="open" tab-order="anchor"
        placement="above-start" :cross-offset="offset" pixel-snap
        width="auto" height="auto">
  <div role="note" tabindex="-1" autofocus @focusout="left">说明文字</div>
</dialog>
```

- 手动锚定弹层的 `trap-focus` 是宿主扩展，需要渲染器 `overlay-trap-focus=1`。仅焦点在层内时，Tab 和 Shift+Tab 在层内循环。缺省或写 `trap-focus="false"` 保留原顺序。外部按钮仍能收到指针事件，关闭由组件控制。初次打开前没有焦点且关闭后仍无焦点时，启用该扩展的手动弹层从逻辑源位置继续顺序导航。正向进入后继控件，反向进入前一控件。已有焦点恢复或外部点击获得焦点时，按实际焦点继续导航。`aria-modal` 只声明语义，不启用此行为。
- `tab-order="anchor"` 让弹层在顺序导航中紧随锚点子树。它不改变绘制顺序，也不使手动弹层成为模态框。
- `role="note"` 可以没有名称，默认不接受焦点。`tabindex="-1"` 允许程序聚焦，按 Tab 时跳过。
  文档与每个 dialog 各允许一个显式自动聚焦目标。打开时先考虑可见、未禁用且显式标记的后代。
  仅在 dialog 上写 `autofocus` 时，宿主寻找首个可顺序聚焦的后代。
- `focusout` 的 Rust 监听器可用 `event.related_target().and_then(|t| t.as_element())` 读取即将接收焦点的元素，
  包括未设置 ID 的元素。离开文档时相关目标可能为空。克隆的目标不能借用派发期间的活动引用。
- `above-start` 优先在上方沿起始边对齐。`cross-offset` 接受带符号的有限 px 字符串，支持动态绑定。
  上下定位时正值向右，右侧定位时正值向下。宿主先偏移，再限制在视口内，最后按 `pixel-snap` 选择是否吸附到设备像素。
- 回归见 `tools/events/NoteAutofocus.rv`、`NoteTab.rv`、`NoteOffset.rv` 和 `FocusReference.rv`。
  外部按下使正文失焦并卸载时，释放仍应激活外部按钮一次。该用例用 `clickAt` 覆盖真实按下与释放路径。

### Rust 作用域插槽与提示层

插槽出口可以提供静态名称的绑定和监听。调用方通过一个参数显式选择接收它们。
例如，提供方可写 `<slot :aria-label="caption" @focus="enter()"/>`，调用方可写
`<template #default="trigger"><ActionButton v-bind="trigger">保存</ActionButton></template>`。
省略作用域参数并直接传入按钮时，出口属性和监听不会附加到按钮上。

当前 Rust 编译器支持单个投影根和整组 `v-bind`。声明的普通 Prop 从提供方的同类型
字段或 getter 取值，支持可选值。原生监听器和未声明的 DOM 属性附加在实际根元素上。
投影内容及调用方自己的监听仍在调用方作用域求值。
同一阶段的同类原生监听按模板书写顺序派发。`v-bind="trigger" @focus="visit()"`
先执行插槽提供的监听，交换这两个属性则先执行 `visit()`。不要用该写法替代组件自定义
Emit 或双向绑定。动态键、解构及重复属性合并没有纳入此路径。

提示内容可以用 `<dialog popover="hint" v-model="open" width="auto" height="auto">`
承载。提示不接收焦点。需要让指针从触发器进入提示正文后仍保持展开时，在正文的
`pointerenter` 中取消关闭任务，在 `pointerleave` 中重新计时。正文悬停命中需要
宿主支持提示子树的移动事件。

锚定弹层的 `pixel-snap` 是 Ruvue 定位扩展，需渲染器提供 `overlay-pixel-snap=1`。
显式添加该字面量属性后，弹层按设备像素对齐。省略时保留原定位。

### 模板点击与表单默认动作

在提交或重置按钮上使用 `@keyup.a="$event.currentTarget.click()"` 时，
原生按键触发的模板操作先派发可取消的 click。按钮仍已挂载且点击未取消时，
宿主把请求交给现有表单流程，按处理时的归属执行约束校验、提交或重置。
点击被取消时不产生对应的表单请求。提交回调可从 `submitter` 取得按钮。
`ActivationForm` 对照 `tools/events/form.py` 的 HTML 与 Vue 结果。

宿主在 click 派发结束后、外层 keyup 冒泡继续前检查必填约束。
有缺失值时按文档顺序向各个无效控件派发不冒泡、可取消的 invalid。
取消 invalid 只抑制该控件的默认提示，无效表单仍然不能提交。宿主在取得可变场景后
将焦点移到第一个未取消提示的无效控件。通过校验或指定跳过校验时同步派发 submit。
reset 不执行必填校验。
脚本在提交或重置按钮上调用 `click()`，或通过 `dispatchEvent()` 派发
`MouseEvent("click")` 或 `PointerEvent("click")` 时，宿主按当前挂载实例查找表单归属。
Rust 在取得传播路径时按原始接口和区分大小写的事件名判定激活资格。脚本构造器将接口保存在事件的私有状态中。
同名的 Event、CustomEvent、WheelEvent 和 DragEvent 仍按类型名分发给监听器。它们不预切换复选框或单选框，也不触发提交和重置。
此边界由离线 Chrome 159 对照验证，见 tools/events/choice_dispatch.py、form.py 和 DispatchChoice、ScriptForm 场景。
脚本在调用返回前收到相同的可取消表单事件。宿主执行已获准的动作前再次核对归属。
`ScriptForm` 验证取消提交、取消重置和允许重置。允许重置会恢复控件的实时值，
不会合成 input 或 change，因此绑定的应用状态保持原值。应用负责链接导航。

### 模态对话框的取消与清焦

按 Escape 时，宿主在输入法、拖动和提示层处理后向当前对话框发出可取消的 `cancel`。监听器同步读取 `tasks.host().document().active_element()`。取消默认动作和是否更新组件模型由两条路径决定。清焦后仍可收到 `cancel`，不能依靠焦点为空来阻止请求。

浏览器原生双层 `showModal()` 对照中，关闭内层后焦点恢复至外层触发器。显式 `blur()` 后活动元素为 body，外部按钮仍无法取得焦点。两种情况下 Escape 都向外层发出 `cancel`。Ruvue 将没有活动业务元素映射成 `None`。额外的遮罩清焦策略见[模板语言](language.zh-CN.md)。

`tools/events/matrix.py` 的 BackdropFocus 验证内层遮罩关闭时没有瞬时回焦、同步读取空焦点和正反 Tab 导航。Modal 验证旧策略仍恢复外层触发器。两者使用相同的模态焦点约束。

### 联验与未完成记录

- cli54 与 b98140d 的 joint54.log 覆盖 46 条宿主路径、358 个场景步骤，QuickJS 和 V8 各拒绝一次伪造的输入事件。涵盖拖动取消、组合输入取消、换行、透传、重复插槽、显式模型与受控输入。Rust 的静态与动态宿主分开计数。
- cli55 与 2b3c739 在四档分隔线对照中均为零差。cli57 的 OptionalName 和 OptionalRange 在两个 Rust 宿主各通过 4 和 9 步。进度条八组各 20 步，320 个确定值区域零差，40 个无值区域仍有差异，最大通道差 8。对应原始报告位于本地 target/rf-probe/badge55/target/rust/dividers-5eqrv19o 和 badge57/target/rust/progress-uhifoh73。
- 监听是否可异步收尾须基于回调身份和本轮调用顺序判断。once 在回调前注销，只统计剩余监听会将后续监听误认为当前监听。event_target 的 once_removal 测试覆盖首次取消、后续读取和再次派发。
- Rust Router 的自定义事件与脚本主动派发分别验收。脚本通过 `ruvue/host` 导入 `Event` 和 `CustomEvent`，类型入口见 [dispatch.d.ts](../types/dispatch.d.ts)。`el.dispatchEvent(event)` 同步调用同一 Worker 的元素监听器，使用 Rust 逻辑路径和相位顺序。事件的 `detail` 留在原 VM，支持引用身份和嵌套派发。无平台默认动作，`isTrusted` 为 false。同一 Worker 内的脚本模板方法与元素监听器接收同一事件对象。模板在每个阶段按 Rust Router 的存活令牌领取监听，先消费 once 再执行修饰符，随后直接在 VM 中调用方法。TemplateDispatch 验证合成键盘和鼠标事件的按键、组合键、精确匹配、按钮过滤、祖先捕获、目标取消、脚本注册以及第二次原生点击。同一作用域内的 Document 和 Window 已由主动派发测试覆盖，跨 Worker 派发仍未覆盖。MixedOrder 通过同一元素的模板动态名与命令式监听交错测试。原始 click 先注册模板，切到 pointerdown 后再切回 click，重新绑定的模板排在已有命令式监听之后。主动派发与指针按下、释放均按各自事件的注册顺序执行。平台输入的脚本 WebElement.addEventListener 与模板监听在 Rust Router 的同一派发中同步执行。PlatformListener 检查 click 捕获、目标和冒泡的取消状态、once 与 passive，以及 beforeinput 取消写入、立即停止和后续输入。Rust 端通过 EventNotice 拉取的通知只用于事后观察，无法取消已经完成的默认动作。浏览器差异与最终统一回归仍需核验。


### 单选按钮的方向键顺序

同组原生单选按钮跨多个容器时，方向键按展开后的逻辑树前序移动。一个重复组件
包含两个选项时，先经过同一实例的两个选项，再进入下一实例。组名、表单归属、
禁用与隐藏状态仍参与分组和筛选。左右键随当前项的书写方向切换，上下键保持
前后顺序，越过端点后循环。

用 `tools/events/matrix.py` 的 `--case RadioOrder --case RadioOrderRtl`
检查三对选项的焦点和 change 记录。运行 `python tools/events/radio_order.py --browser <chrome>`
可用相同按键和断言检查浏览器的焦点与选中状态。

### 单向选择与合成派发复审

`<select :value="selected">` 允许读取 Rust 字符串字段和返回
`Option<String>` 的只读方法。缺省时取最后一个带 selected 的选项，
否则取首个可用选项。显式空串可以选中空值项。用户改变选择时依次发出
input 和 change。input 读取提议值。若父级在 input 中改写绑定值，
change 读取更新后的选项值，包括禁用项，找不到匹配项时读取空串。
SelectRewrite 同时验证监听器读到的目标值和父级状态。绑定值未变时，
若所属组件在 input 期间更新了渲染内容，change 读取重新应用的绑定值。
若只更新未显示的字段或其他组件的文本，则保留提议值到 change，随后恢复投影。v-model
另有目标阶段的模型写入。当前限静态、值唯一的单选项，动态替换选项待验。

检查单向绑定时，需要区分“找不到匹配项”和“选中空字符串项”。对选项值依次为
`a`、`b`、`c`、`""` 的单选框，将 DOM 属性 `select.value` 写成 `"other"`
后，Chrome 159 的 `value` 为 `""`、`selectedIndex` 为 -1，且
`selectedOptions.length` 为 0。显式写入 `""` 则选中第四项。组件库可能在
无匹配时自行选择首个可用项，不能据此改变原生绑定的回退规则。验收还须分开
记录事件同步阶段的目标值和重新渲染后的选项，避免把受控拒绝误判为未发出请求。

收起的单选下拉框按原始选项顺序导航。当前项即使禁用也保留其位置，
方向键沿对应方向跳过禁用项，到边界保持原值。无匹配值时向下选择首个
可用项，向上保持未选中。Home 和 End 分别定位首尾可用项。
PageUp 和 PageDown 按 Windows Chrome 159 实测跨三个位置，禁用项计入距离。
落点禁用时沿原方向继续找，到边界则取途中最后一个可用项，找不到时保持原值。
SelectOrigin 与 SelectRendered 使用同一组 43 步键盘操作。前者将输入记录缓存到
change 时再显示，后者立即显示，Chrome 159 与 Vue 3.5.22 对照中十二次 change
读值不同，其中五次来自翻页。SelectScope 在父级捕获阶段观察子组件的选项，
由子组件在 change 中更新显示。SelectRoot 使用单个 select 作为组件根节点，
不增加布局容器。父级在 input 冒泡和 change 捕获时都应读到新选项。
SelectRootPopup 另外验证点击已选项不会重复派发这两个事件。
SelectBubble 在同一次 change 中依次检查父级捕获、子级处理和父级冒泡。
前两者读到 b，子组件更新可见文本并重新应用绑定值后，父级冒泡读到 a。
事件标识与传播路径保持不变。SelectRebind 由目标监听器改写绑定值，
父级冒泡先读到第三个选项 c，下一次改为无匹配值时读到空串。
浏览器探针同时核对事件标识、传播阶段、目标值及可信标志。
尚未覆盖始终不渲染时浏览器保留当前选择的行为。

脚本事件保留在同一 Worker 的 VM 中。Rust 在每个阶段按事件名和捕获标志
取监听令牌，调用前复核令牌，执行一次性注销和有序修饰符。逻辑文档只保留
指向 Router 监听的弱引用。原生回调内创建的订阅可参与当前脚本派发，
需要 Scene 的设备钩子留到同步时安装。不得持有场景的可变借用调用脚本。
原生输入和脚本派发分别消费同一模板监听的 once 状态。此验证不覆盖跨
Worker 传播或原生 WebElement 订阅的同步取消。

- cli94 与 Ruvis eda62cd 的 TemplateDispatch、DynamicDispatch、
  Dispatch 各覆盖两种脚本语言、两种引擎和两种宿主，共 24 条路径。
  复测命令见 [事件场景](../tools/events/README.md)。
- RSwitch 使用 cli81 与 a891f34，在 8 组共 2536 步中通过几何、
  色样及区域门槛。RSelect 使用 cli90 与 eda62cd，4 组共 552 步，
  440 框和视觉区域通过。通过门槛不等同于像素完全一致。
- Windows Chrome 159.0.8154.113 的 48 次键盘操作确认单行只读输入
  非 Shift 向下键折叠至开头。cli95 与 eda62cd 的离屏 RSpinButton
  通过 1720 步、1560 框和 520 个视觉区域。取消编辑后，页面显示 1.75，
  React DOM 的 aria-valuenow 为 9，AX 值为 5，原生为 1.75。
  保留 12 项严格差异，未模拟参考端相互矛盾的状态。

### Rust 编辑器的显式值写入

`WebElement::set_value(&str) -> bool` 作用于已挂载的非密码单行输入框与多行编辑器。
需要 Ruvis 同时声明 `editor-value=1` 和 `key-value-requests=1`。
显式赋值不派发 `input` 或 `change`，也不提交 `v-model`。监听器用
`event.target().as_element()` 取得实例，调用 `value()` 和 `selection()`
读取当前显示串与 UTF-16 选区。Rust 编辑器事件中，已填充的 `event.target().value`
是这次派发的快照。例如 `input` 监听器把 `x` 改为 `Local` 后，祖先读取快照
仍得到 `x`，读取目标元素的 `value()` 则得到 `Local`。密码值不向监听器公开。

显式写入在绑定的原始声明未变时保留。单行与多行输入框共用 `"A\nB"` 时，
前者显示 `AB`，后者保留换行。刷新其他字段不会撤销显式写入。把声明改成
`"AB"` 属于实际变更，即使单行显示的规范化结果相同，也要应用这个新值。
这一点也适用于 `v-model.lazy`。原始声明不变时，用户键入的草稿仍等到
`change` 才提交。宿主只在需要区分原声明与显示值时额外记录声明，
密码框在首次挂载及后续刷新时都不进入这份记录。

- 规范化后与当前显示值相同的写入保留选区和预编辑。其他写入结束预编辑，
  将选区折叠至新串末尾。同一回调先改值再写回原值，仍保留中间写入的作用。
- 后续监听器可以同步读取已接受的值。由输入监听器请求的焦点转移在宿主交还编辑器后执行，
  焦点回调可以读取和改写目标值，后续 `focusin` 可见这次写入。
- 当前按键目标的写入在按键默认动作前按序落实，
  取消按键不回滚显式写入。预编辑接管的按键继续由输入法处理。
- 缺失能力、断连、密码、非编辑器或超过限制时返回 `false`。
  编辑器自己的 `beforeinput`、`compositionstart` 和 `compositionupdate`
  发生在原生编辑尚未落实的阶段，该阶段对同一编辑器写入也返回 `false`。
- 单个值上限为 1 MiB UTF-8。监听器写入在宿主下一次处理前至多排入
  256 次改值，规范化后合计不超过 1 MiB。空操作不占用待写队列。
- `python tools/events/editor_values.py <CLI> <Ruvis>` 分别检查开发与静态 Rust
  路径，包括无监听绑定、断连重挂、密码拒绝、同值回声、组合写回和按键顺序。
  `EditorLazy` 还检查共享声明中的换行变化和失焦提交。
  此项只覆盖 Rust 接口。未增加脚本绑定。

### Rust 组件的定时动作

`tasks.after_action("spin", 100, "repeat")` 在组件实例上安排一次延迟调用。
`fn repeat(&mut self, props: &Props, tasks: &mut Tasks<Self>) -> Vec<Emit>`
读取执行时的属性，返回值走组件通信路径。它可以再次安排同名任务。
同一个实例内同键替换，`tasks.cancel("spin")` 和卸载均取消等待中的调用。
方法必须是无需调用方传参的组件动作。未知方法或依赖原始事件的方法返回
`TaskError::Unavailable`，保留原定时器。定时动作不创建 DOM 事件，也不能延长
原事件的取消期限。双宿主用例见 `tools/events/TaskParent.rv`。

需要 [HTML 计时器嵌套规则](https://html.spec.whatwg.org/multipage/timers-and-user-prompts.html#timer-initialisation-steps)
时，Rust 组件可用 `tasks.set_timeout_action("next", ms, "repeat")`。
它沿用上述替换、取消和动作校验。参数为 0 至 2147483647 的整数毫秒，
零延迟使用宿主最小正时长 1 毫秒。当前计时任务的嵌套层级超过 5 时，
新计时器至少等待 4 毫秒。一个连续链中第七次调度开始受此限制。
层级随当前任务传递，包括同步调用其他实例的情形。新的用户操作从头计数。
`after_action`、`after` 和 `every` 仍使用原来的正整数延迟。

### 同一阶段的混合监听

脚本主动派发时，模板监听和程序监听共用 Rust Router 分配的注册序号。
脚本按序号合并当前阶段的两个快照，在调用前复查移除和 once 状态。
序号以十进制字符串传输，避免 JavaScript Number 对大整数的舍入。
动态事件名变化会重新注册，新监听排在已有监听之后。
`MixedOrder` 验证首次派发、切换和切回的顺序以及取消返回值。

### 范围输入与链接

- `input[type=range]` 在值变化时发送冒泡的 `input`，提交时发送 `change`，两者使用 `Event`。处理器读取 `event.target().value`。键盘每次有效变更提交，拖动中连续更新，释放时提交一次。受控父组件同步拒绝后，提交读取恢复的值。横向、纵向、禁用和拒绝由 `RangeInput` 及真实组件覆盖。当前联验使用 `:value`、`@input` 和 `@change`，未证明范围控件的完整表单与双向绑定行为。
- 动态链接的 Rust getter 可返回 `Option<String>`。当 `href` 为 `None` 时省略地址，显式 `role="link"` 保留语义。空字符串仍是存在的地址。可选 `tabindex` getter 的 `None` 交由元素默认行为决定，`Some(-1)` 跳过顺序导航但允许点击聚焦。点击提供 `PointerEvent`，应用负责实际导航。当前语法仍要求声明 href，不支持完整的浏览器导航和历史栈。
- cli110 与 c93ff2e 对 G4kB2D 的四档 1240 步通过，80 个刻度采样零差。cli113 与 6282f3d 对 PAmtkn 的四档 1708 步、1400 框和 320 个区域达标。两项证据分别在本地 `target/rf-probe/badge110/target/rust/sliders-p8zp_dii`、`target/rf-probe/badge113/target/rust/links-a_6185sw`。区域门槛允许局部像素差，双线下划线避让下伸字形仍有差异。


### 跨宿主验证

- `SlotForward` 覆盖 Rust 组件默认插槽和具名插槽的条件转发。Vue 3.5.22 对照中，无条件转发会创建插槽函数，即使函数最终没有渲染子节点。此时接收方的插槽存在性为真，但仍显示接收方的回退内容。使用 `<template #icon v-if="!!$slots.icon">` 可以在外层缺少图标时省略函数。当前支持调用点可确定的插槽存在性及其取反，动态字段控制的插槽声明仍需单独实现。
- `PlatformListener` 对照同一 Worker 中模板与命令式监听器的同步取消、事件和元素引用身份。路径用挂载实例关联根文档的元素，标识以十进制字符串传输，避免 JavaScript 数值精度丢失。同一 Worker 内平台事件和脚本构造的事件共享 Event 原型。Chrome 原生与 Vue 对照使用同一份 JS 处理器，14 步中的五次日志断言一致，覆盖只读字段、派发中拒绝重派及派发后复用已取消事件。点击同时验证 PointerEvent、MouseEvent、UIEvent 和 Event 原型链，文本输入验证 InputEvent。控件的普通 input 不附加文本编辑字段。组件独立作用域的元素缓存和跨 Worker 引用仍需分别验收。
- TypeScript 从 `types/ruvue.d.ts` 引用事件声明。脚本 `EventListener` 使用同步事件，原先的 `EventNotice.targetId` 改为 `event.target.id`。Rust 的 `Subscription::drain` 仍为事后观察。脚本清理仅拉取失效订阅编号，不再重复投递事件。
- 本次类型审查以 ba30972 的声明摘要 `d405e72e0e870a391e92b8fa4ecfb90cc4bd05f79e031932d15c573031614fcb` 为起点。核验差异只包含事件入口引用、监听器签名和旧通知类型删除。完整 Web 门禁分别校验主声明、派发声明与事件清单，另用严格 TypeScript 用例验证同步控制和非法字段。

### 脚本监听路径的序列化成本

运行 `cargo run --locked --release -p ruvue-runtime --example event_cost -- --script-path`。每组预热 20 批，采集 200 批，每批派发 256 次合成 click。对每批的单次平均耗时取分位，再对三个进程的分位取中位数。两版交替启动，使用相同参数及回调计数断言。候选直接将元素 ID 和挂载标识写入 JSON，避免为各列分配向量和为每个挂载标识创建临时字符串。没有跨回调缓存路径。

|深度 / 监听器总数|原 P50 / P95（ns）|流式写入 P50 / P95（ns）|
|---|---:|---:|
|1 / 1|671 / 689|606 / 619|
|8 / 8|26589 / 27330|9775 / 10380|
|32 / 64|409094 / 491341|211799 / 294441|

本地 Windows Release 测量仅覆盖 Rust 派发、监听字段投影和路径编码。机器同时有联编任务，32 层候选第三轮 P95 为 663735 ns，高于同轮基线 491341 ns。数据不能证明端到端长尾下降，未计 Worker 通信、脚本引擎、布局和渲染。

### 脚本事件构造器

从 `document.defaultView` 读取事件构造器。同一 Worker 内模板监听和命令式监听共用事件原型。能力清单 `scriptHost.scriptDispatch.defaultViewConstructors` 列出窗口构造器，模块直接导出仍限于 Event 和 CustomEvent。构造器仅接受已声明的字段子集，专用接口的全部 Web IDL 转换、平台设备数据与浏览器对象方法仍需独立核验。

```ts
const view = document.defaultView
const event = new view.PointerEvent("ink", {pointerId: 7, bubbles: true, cancelable: true})
const accepted = document.getElementById("pad")?.dispatchEvent(event)
```

用 `python -B tools/events/receivers.py --browser CHROME --out REPORT.json` 对照浏览器和
[脚本事件实现](../crates/ruvue-compiler/src/event.js) 的原型读取器。检查接收者时以创建时的真实接口为准。
例如 PointerEvent 可使用 MouseEvent 的 button 读取器，普通 Event 即使换成 KeyboardEvent 的原型，
也不能读取 key。修改真实键盘事件的原型不会抹掉接口身份。此对照仅覆盖原型属性和返回类型，
时间戳只比较类型。它不证明按键可信度、初始化参数转换或宿主派发正确。
另用 `python -B tools/events/matrix.py CLI RUVIS --case EventBus` 在实际脚本宿主复验。

脚本事件的 isTrusted 为 false。监听器可以取消派发，脚本派发不会触发系统输入或外部导航。选择控件的预激活、取消回滚和成功通知见上文。

### 构造参数与动态监听验收

`PlatformListener` 按基类在前、同层字典成员按名称排序的顺序读取支持的参数，覆盖只读属性、整数截断与回绕、单精度压力值、有限双精度坐标、可空输入文本、非法 Symbol 和对象引用。传入的窗口、元素和事件数据对象用弱引用标识来源，普通对象不能伪装为宿主对象。未实现完整的浏览器 Window、FormData 或 DataTransfer 构造环境。

`python tools/events/mixed_order.py --browser <chrome>` 提取 JS 夹具中的真实处理函数，和 Vue 3.5.22 比较 19 步的六次日志。用 `matrix.py` 的 `--case MixedOrder` 在两个脚本引擎的开发和编译宿主重复 JS、TS 两组。Chrome 159 的六次日志与八条宿主路径一致。该用例不验证跨 Worker 注册顺序。

### 菜单委托与回调期间的焦点

原生 button 可声明 menuitem。菜单祖先监听冒泡 click 时保留 menu 语义，键盘顺序仍按逻辑树与 tabindex 决定。getAttribute("role") 只读取作者显式声明的值，属性名忽略 ASCII 大小写。MenuDelegate 同时验证键盘激活、禁用项和悬停聚焦。

原生输入回调占用场景期间，监听器提交的 focus 请求按顺序记录实例与事件节点。宿主恢复可变访问后重新检查身份，调用保留输入方式的聚焦操作并同步焦点事件。监听器按最近一次挂载状态拒绝原生禁用和隐藏目标，保留仅 aria-disabled 的可聚焦控件。此时 activeElement 读取最后一个通过初筛的请求。原生场景在提交时复核焦点资格。对监听器发起的聚焦操作，宿主在每个焦点事件派发结束后先处理新请求，再继续原流程。重定向成功后跳过被打断目标尚未派发的 focus 和 focusin，原节点仍收到 focusout，已失效的 relatedTarget 置空。每批最多追加 1024 个重定向请求，超出时输出诊断并丢弃超额请求。

RedirectFocus 将 blur、focusout、focus、focusin 四个阶段分别与 Chrome 中的 Vue 模板对照。此用例验证事件之间的顺序和最终焦点。同一处理器调用 focus() 后的下一行代码、同一事件的后续监听器和原生只读回调内的操作仍可能先于嵌套焦点事件执行。

MenuDelegate 与 menu_focus.py 使用同一份 Vue 监听器核对连续请求。初始聚焦 Copy，指针移入后依次请求 Delete、Copy、Delete、Delete，再尝试禁用及隐藏目标。Chrome 159 记录四次实际聚焦，含初始 Copy。每次从 Copy 切换到 Delete，blur 和 focusout 均读不到带 ID 的活动控件，focus 和 focusin 均读到 Delete。此检查不区分浏览器的 body 与宿主的空引用，也不证明事件在 focus() 返回前派发完毕。

当渲染器声明 focus-eligibility=1，宿主在同步逻辑树时查询程序聚焦资格。内层模态打开时，向外层触发器和主窗口按钮调用 focus() 均不得改变 activeElement。判断不依赖 Tab 顺序，保留 tabindex=-1 的程序聚焦。缺少该能力时仅能提前排除隐藏和禁用目标，模态范围由提交时的原生调用复核，回调内读值可能提前变化。

DetachedFocus 按实例身份验证卸载后的引用。旧引用在节点移除和同 ID 节点重新挂载后均为断开状态，不能转交焦点。渲染器具备 `element-blur=1` 时，普通元素因 `v-if` 被移除且仍持有焦点，宿主在销毁该元素前清焦。弹层关闭先执行自身回焦，虚拟行的焦点暂存沿用独立流程。
`tools/events/detach_sequence.py` 在浏览器中分别用 Enter 和指针移除当前按钮。两次移除后都应回到文档默认焦点，后继按钮的获焦次数保持不变。此用例未覆盖同一监听器内嵌套卸载。

### 复选框预激活与回滚

原生禁用控件跳过预激活。点击时先试选，监听器取消、目标失效或调用栈异常展开时执行回滚。
确认提交后才发送 input 和 change。仅在 click 返回后检查路径上是否还有这两类监听器。
两类都没有才跳过通知。input 过程中新增的 change 监听器能参加随后派发。
`standard_events` 中的 `activation_guard` 用例覆盖这些动态注册和异常恢复边界。

本地 Windows x64 release 的 `event_cost --checkbox` 使用逻辑核心 4，六轮交替，
每批 256 次，报告各轮批均值分位数的中位数。基线已有异常回滚保护，候选将回滚闭包
改为静态类型并跳过无人观察的两次路径派发。只注册 click 监听器。

|路径深度|监听器数|基线 P50/P95 ns|候选 P50/P95 ns|
|---|---|---|---|
|1|0|828.5 / 1079.5|241 / 292|
|8|16|2367.5 / 3021.5|1260 / 1660|
|32|64|8392 / 9337.5|4469 / 4958|

同机有并行构建。只改变闭包表示的较早试验在 32 层 64 监听器下 P50 从 9332 增至 12335 ns，
未观察到稳定改善。此处结果只覆盖 Rust Router，不能用于推断含 input 或 change 监听器时的耗时、
端到端延迟或进程分配量。

### 混合组件中的脚本事件

JS 或 TS 父组件包含 Rust 子组件时，单参数 DOM 监听方法和显式的 `handle($event)`
使用脚本宿主的事件投影。Rust 派发器决定同步取消与传播，脚本实例按本次派发的身份
复用事件对象。冒泡监听器可以读到目标监听器设置的 `defaultPrevented`。
派发结束后，保存的事件仍有取消结果，`currentTarget` 为空，`eventPhase` 为 0，
`composedPath()` 返回空数组。

用 `tools/events/matrix.py` 的 `--case AdapterEvent` 在 QuickJS、V8 分别运行
JS 和 TS 父组件。场景通过坐标点击验证目标与冒泡阶段的对象身份，并在后续操作中检查
保存的对象。被取消的点击仍有监听器接收，空白区坐标没有动作时测试仍会报错。
同一矩阵的 `AdapterChoice` 和 `AdapterChoiceValue` 复用原生控件的断言，检查取消、
模型值和目标的 type、checked、indeterminate、value。`AdapterSearchScript` 区分
键入时的 InputEvent 和 Escape 清空时的普通 Event，单独检查浏览器扩展 search。
`AdapterDelegate` 把同一组 click、input 和 change 监听器移至祖先，检查冒泡阶段实际目标的控件类型和值。
`AdapterMixed` 让同一祖先的 input 监听器依次接收勾选、键入、Escape 清空和取消勾选，
检查表单目标切换后事件类型、冒泡阶段和目标字段是否正确。
用 `python tools/events/adapter_mixed.py --browser <chrome>` 复用 JS 夹具的监听函数和场景，
分别核对 HTML 和 Vue 3.5.22 中呈现的文本及清空后的焦点。
用 `python -B tools/events/adapter_targets.py <cli> <ruvis> --browser <chrome> --vue <vue.global.prod.js>`
离线核对 document 的程序化监听。先用相同监听函数比较 HTML 和 Vue 3.5.22，再分别运行
QuickJS 和 V8 的 JS、TS 纯脚本及含 Rust 子组件的模板。每组比较捕获与冒泡的完整记录，
包括事件构造器、目标 type、checked、value、输入数据、inputType 和 relatedTarget。
两条路径分别覆盖复选框、单选框、搜索框的切换与清空，以及全选后同文替换、Enter、表情字符删除。
搜索事件可能延迟到下一帧，浏览器每次读取前等待两帧。此处核对事件顺序与字段，不测派发延迟。
用 `--case AdapterBridge` 验证跨语言的同一次点击。JS 或 TS 父组件注册捕获与冒泡监听器，
Rust 子组件在目标阶段处理原生按钮点击。首次点击由 Rust 取消默认行为，父组件冒泡时必须
看到捕获时保存的同一对象及取消结果。第二次由父组件在捕获时取消，Rust 必须读到取消状态
并阻止冒泡。两次派发结束后，都检查保存对象的 `currentTarget`、`eventPhase` 和
`composedPath()` 已复位，`defaultPrevented` 仍为真。运行
`python tools/events/adapter_bridge.py --browser <chrome>` 可在 HTML 和 Vue 组件树
中使用同一组父监听函数和点击步骤复验。浏览器子按钮用 JS 表达相同的目标阶段操作。

用 `--case AdapterGrid` 检查网格行与单元格的可选选中状态。
脚本祖先在捕获阶段读取 aria-selected，依次核对缺省、false、true、缺省和 false。
普通单元格始终不声明该属性。Rust 子组件取消 Enter 默认动作后，冒泡监听器
读取同一个事件对象并检查 defaultPrevented。JS 和 TS 分别在 QuickJS 与 V8 上执行。
`tools/events/adapter_grid.py` 用相同操作对照浏览器原生 DOM 和 Vue。
`--case GridSelection` 另验内嵌复选框的焦点、空格激活和点击委托。
已布局的零高网格单元格保留行列索引和选中语义，不增加绘制或指针命中区域。

用 `--case AdapterActive` 检查脚本祖先与 Rust 活动后代之间的同步派发。
同一父节点在 ListBox 和 Menu 间切换时保持焦点，活动项仍为 blue。
捕获监听器按当前角色读取 aria-selected 或 aria-checked，未声明的属性返回 null。
子组件取消 Enter 默认动作后，冒泡监听器读取同一事件对象的 defaultPrevented。
JS 和 TS 都在 QuickJS、V8 上核对，浏览器对照见 tools/events/adapter_active.py。

用 `--case AdapterOrder` 检查重复的 Rust 子组件和脚本父组件。方向键改变原生
单选按钮时，Rust 子组件记录 change，JS 或 TS 祖先依次记录 input 和 change。
每次均应看到新选中项的值、已选状态和冒泡阶段。浏览器对照复用
`tools/events/radio_order.py`，同时校验焦点、选中状态和两类通知的顺序。

开发模式另用 `watch_dom_listener_accepts_bare_methods_and_explicit_event_arguments`
验证编译和事件类型诊断。这些检查未覆盖窗口中实际热替换后的监听器重绑。

### 桌面监听端口与热更新

桌面窗口创建和离屏宿主首次结算均调用 `Bridge::connect_listeners`。
回调在挂载时取得端口副本，必须先连接再挂载。以后结算复用同一端口，
文档查询和焦点请求继续关联该窗口。只检查视图修订成功会漏掉断开的监听器。

在 Windows PowerShell 5.1 中用 `tools/check-rust-watch.ps1` 的 `-Saves 8` 场景复核。
修正前第九次修订已确认，随后 Increment 引发 `Script host: Closed`。
修正后 cli191 配 d01e938 完成八次保存，P50 32 ms、P95 40 ms，最后点击显示 Revision 8 1。
另用 `-Mixed quickjs -EventBinding` 和 `-Mixed v8 -EventBinding`，同一实窗移除组件
监听后发送不改变接收值，恢复监听后达到 Send 3、Received 4。此处通过 Windows
自动化接口激活控件，未测物理鼠标。

### 复选框激活分配量

Windows Release 使用 `python -B tools/events/allocations.py --offline`，
通过 stats_alloc 0.1.10 统计系统分配器。每组预热一次，再统计 1000 次点击，
每次新建事件。探针断言取消结果、首次选中状态和各事件回调次数。
下表为整批分配次数 / 重分配次数 / 分配字节，未计入组件挂载、Worker、VM 和绘制。

|逻辑深度|无监听、仅 click 或取消 click（各组相同）|正常 click 后通知 input 和 change|
|---|---|---|
|1、32|0 / 0 / 0|0 / 0 / 0|
|33|1000 / 0 / 512000|3000 / 0 / 1536000|
|96|1000 / 1000 / 1024000|3000 / 3000 / 3072000|

同组单选框需要两个兄弟节点，因此只测深度 32、33、96。每组 1000 次点击，
交替切换的三项计数与表中右列逐行一致。取消切换和重复点击已选项都只派发
click，计数与中列逐行一致。探针在预热和整批结束后分别核对两项的选中状态，
并检查整批 input、change 回调次数。建组与路由器初始化发生在计量之前。

超过栈内路径容量后，各事件独立构建路径。前一个监听器可能修改节点和监听，
不能直接把首次派发的路径及监听快照沿用到后续两次派发。

### 禁用按钮内部的程序点击

以 `main > button[disabled] > span` 对照 Chrome 159。指针点击文字时，
只有 span 的目标阶段监听执行。模板调用禁用按钮自身的
`$event.currentTarget.click()` 无效果，调用 span 的同一方法则经过完整
捕获和冒泡路径。直接 dispatchEvent 也不按禁用祖先截断。用户输入的截断
边界按浏览器实测记录，不能由 isTrusted 单独推断。

### 原始输入期间的同步几何读取

在原始输入路由和控件激活预览期间，UI 线程在回调作用域内只读借用场景，
通过监听回复通道解析 `get_bounding_client_rect()`。控件句柄只在所属
宿主解析，Rust 组件拿到独立的矩形数值。作用域结束即撤销借用。支持
intersection geometry 的渲染器优先返回含滚动与变换的客户区矩形，
无此样本时只能读取已提交布局。此路径不强制执行布局，也没有为
异步通知或任意 Worker 回调开放场景访问。

使用 `tasks.after_frame("move", |state| state.running = true)` 在下一帧更新状态。
动态 `:style="{ transform: placement }"` 支持 translate、rotate、scale、
matrix 及相应二维单轴函数，平移长度可用 px、百分比和零。按声明顺序
解析到 CSS 运动计划，与静态变换共用操作数解析、插值及变换原点。
动态字符串暂不支持嵌套 calc。减少动效由媒体查询中的 transition 声明控制。

同步监听与普通宿主查询共用客户区矩形计算。ClientRect 对照中，宽 400、
高 280 的元素水平平移 20px，再向右滚动 40px、向下滚动 60px。
点击监听和 10ms 定时回调分别在滚动前得到 (20, 0)、滚动后得到
(−20, −60)，宽高不变。Chrome 159 三档设备比例结果一致。宿主首轮
1× 在 Rust 双宿主及 JS、TS 各两种引擎的共享与编译路径均通过。


### CSS 平移结束与子树卸载

视口裁剪决定绘制和命中。已获得焦点的控件随祖先平移到视口外时，仍可保持焦点。
普通条件子树卸载前，宿主先清除内部焦点，再按逻辑源序记录仍挂载的前一个兄弟。
若同级没有前项，继续向上查找。记录顺序导航起点不会聚焦该兄弟。
下一次 Tab 从它的子树之后继续，Shift+Tab 从该子树末项向前。
模态与非模态浮层先执行自己的关闭策略，已经恢复的焦点不会被这一步清除。

Chrome 对照脚本 `tools/events/motion_focus.py` 分别观察无填充和保留末帧的动画。
`MotionFocus` 与 `MotionReverse` 在结束前 5ms 检查焦点，结束时卸载子树，
再检查前向与反向导航。前项的 focus 计数能区分瞬时回焦与真正的键盘导航。

鼠标静止时，样式同步使用渲染器保留的悬停目标。平移动画结束后若不再贡献变换，
重新计算命中可能触发边界事件。若末帧继续生效，下一次同坐标移动仍可改变命中。
宿主把最后一个鼠标目标与真实输入派发共享，目标变化交给同一条事件路径处理，
避免下一次移动重复触发进入。按键仍按下或指针已捕获时，保留原输入路由。
`tools/events/motion_hover.py` 记录各次采样的背景色和 pointerover 次数。

### 行内引用与布局通知

`tools/events/InlineName.rv` 及同目录的 JS、TS 版本用相邻行内文字验证
`aria-labelledby` 和 `aria-describedby`。标题从 Notice 改为 Ready 时，
标题 ID 从 title 改为 updated，描述继续引用 note。解析名称时只取引用范围内的文字。
`InlineDom.rv` 还在同步 click 监听期间读取嵌套 span、类名、文本和元素子项数。
连续排版的 span 保留逻辑树身份，不为每个行内片段生成独立布局盒。
开发宿主 IR 39 中，脚本请求派发路径时同时传入事件类型与冒泡标志。升级后重新运行 `prepare` 并重建宿主。

`tools/events/Reflow.rv` 及 JS、TS 版本监听 border-box，在布局通知中读取
`scrollWidth`。首次宽 120 时测得 168，切换为纵向排列。宽 220 时恢复横向，
缩回 120 后再次换行。例子记录的是横排时测得的阈值，避免把纵排后的宽度当成恢复条件。
`tools/events/reflow.py` 提供浏览器对照。读宽度不注册滚动容器，也不主动触发布局。

`tools/events/Announce.rv` 检查播报请求是否送达渲染器，保留原来的 Group 角色和名称。
同帧多条通知可能覆盖，不能仅凭提交成功推断操作系统读屏器已逐条播出。

### 多场景测试的隔离

`ruvue test --matrix` 复用同一入口的编译结果，每项启动独立宿主。
显式场景与矩阵互斥，清单中的默认场景只用于单场景命令。
`tools/events/test_matrix.py` 对比四档单跑和矩阵报告、截图字节及失败后的继续执行。
运行时错误归入相应场景，命令整体返回失败。矩阵格式错误在启动宿主前报告。

### 工具栏跨宿主复验与浏览器差异

IR 39 下，Toolbar 的 21 步和 ToolbarRadio 的 23 步分别通过十条路径，
共 440 步。两条 Rust 路径不加载 VM。JS 和 TS 各在 QuickJS、V8
的 shared 和 compiled 宿主执行。原生 button 即便声明 radio 角色，
仍由 Enter 按下和 Space 释放请求激活，工具栏只委托处理，选中值由组件管理。
Rufluent 普通工具栏和选项工具栏在明暗两色、1× 和 2× 下分别通过
93 步和 177 步。区域门槛通过，日志标点仍有像素差。

Chrome 159.0.8154.113 的四项严格对照仍有差异，附加实验不替代原断言。

- requestSubmit 和提交按钮 click 在 Chromium 134.0.6998.35 上产生的
  submit.composed 为 false，在 Chrome 159 上为 true。两版合成 SubmitEvent
  均为 false。在开放影子根中，两版的 document 捕获监听器均未收到内部提交。
  分开验证属性和实际传播，保留 [HTML 表单提交算法](https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#concept-form-submit) 的断言。
- `wheel.py` 在 Chrome 159 的设备模拟模式下，1.25× 和 2× 都收到
  deltaY=28，但实际滚动分别为 35 和 56 CSS 像素。进程缩放模式
  `--native-scale` 下，HTML 和 Vue 在三个倍率都滚动 28 CSS 像素。
- `motion_edges.py` 在伪元素动画取消时得到 250 ms，预期 50 ms。
  `cancel_delay.py` 固定时钟为 250 ms，在普通元素和 ::after 上分别设置
  0、200、−100 ms 延迟。Chromium 134 与 Chrome 159 的 HTML 和 Vue
  均得到 250 ms。按 [CSS Animations 2 的事件派发规则](https://www.w3.org/TR/css-animations-2/#event-dispatch)
  取动画取消时的活动时间，应分别为 250、50、350 ms。
  `--case CancelDelay` 由 Stop 按钮同时取消正延迟的元素动画和负延迟的伪元素动画。
- `component_emit.py` 常规对照通过。启用 `--reactive-capture` 时，
  Vue 3.5.22 与同步派发夹具读值不同。`capture_timing.py` 复用
  ReactiveCaptureJS.rv，同时记录监听器和微任务读值。在 Chromium 134
  和 Chrome 159 上，真实键入 a 时捕获监听器读到 a，更新日志后，
  首个微任务与冒泡监听器均读到空串，随后退格未再触发 input。
  脚本调用 dispatchEvent 时，两个监听器均读到 a，冒泡时模型已更新。
  两种输入方式单独断言，不以脚本派发替代真实键入。

### E12 键盘与表单入口复审

键盘监听接受一个 KeyboardEvent，或用显式调用选择事件字段。Rust 用
`event.keyboard()` 读取键值、物理键、修饰键和重复状态。JS 与 TS 直接读取
`event.key`、`event.code` 和同一事件上的修饰键。示例见
[原生 Rust](../tools/m35/Keyboard.rv)、[JS](../tools/m35/Keyboard-js.rv)
和 [TS](../tools/m35/Keyboard-ts.rv)。七个位置参数的旧监听器必须在编译时失败。

Rust 的 `event.keyboard().location`、脚本的 `event.location` 和模板的
`$event.location` 都来自同一次按键的物理键码。左侧修饰键为 1，右侧修饰键为 2，
数字小键盘为 3，普通键和缺少物理键码时均为 0。方向键 `ArrowLeft` 无侧别。
不根据显示字符、修饰状态或键名后缀推测侧别。键盘字段后新增的位置槽会移动后续公共字段，
所有消费包需要重新生成。已有的七参数监听器和旧的二进制监听表均无兼容分支。

用 `python -B tools/events/key_location.py --browser CHROME` 采集真实按下和释放。
再用 `python -B tools/events/matrix.py CLI RUVIS --case Keyboard` 核对 Rust 开发与静态两条路径，
以及 JS、TS 在 QuickJS 与 V8 各自的共享和独立宿主。场景同时核对捕获阶段和按键两端的字段，
防止插入位置槽后误读事件阶段。

1. 输入适配器在 `raw_input.rs` 构建键盘事件，经 `Router::dispatch`
   进入 `dispatch_path`。宿主从派发结果读取取消状态，再决定是否提交文字或执行控件默认动作。
2. 编译器与宿主只传标准监听描述。脚本侧 `DiscardSelect` 只清理未采用的选项提案，
   不参与按键路由。二进制绑定保留空列表的单字节零计数。
   `retired_keyboard_counts_and_form_handlers_are_rejected` 逐字节核对 33 字节的空绑定行，
   分别设置后续八个标志并核对往返结果。非零计数、扩展编码的零和旧表单监听标志均拒绝解码。
3. 组件 emit 继续走组件监听器。原 DOM 事件的取消在对应输入周期中判定。
   将组件重排后，点击、组件通知与按键必须绑定到当前行，见
   [列表重排场景](../crates/ruvue-backend-ruvis/tests/fixtures/loop-events/rows.json)。

复验时分别设置 `RUVUE_DEV_HOST=required` 与 `off`，用三份示例运行同一份
[键盘场景](../tools/m35/keyboard.json)。Rust 走 native，JS 和 TS 各走 QuickJS
及 V8。十条路径均须验证逻辑键 Z 与物理键 KeyY 的差别、两组修饰键、重复与抬起。
物理键码可判定位置时，Rust 的 `event.keyboard().location` 和脚本的 `event.location`
用 1、2、3 分别表示左、右和数字键盘。缺少物理键码或位置未知时返回 0。
用 `$event.location` 与 `$event.eventPhase` 同时验证字段位置和捕获阶段。
新增字段会改变生成的绑定参数布局，应用与所用组件库都需要重新 prepare。
另以 [CompositionKeys](../tools/events/compositionkeys.json) 检验组合开始前、
预编辑中和提交后的 keydown 与 keyup。启用 Ruvis `composing-key-preview=1`
时，两种事件的 `isComposing` 均应依次为 false、true、false。预编辑期间按键归输入法处理，
监听器的取消不应取消输入法提交。此项需要支持预览的宿主，旧宿主不发送预编辑按键。

键盘、组合输入与取消行为可在仓库根目录分别复验。下列命令使用已经构建的
CLI 和启用组合按键预览的 Ruvis 源码路径。保留正常提交和取消两个场景，
以免仅验证按键标志而漏掉编辑器的最终状态。

```powershell
python -B tools/events/composition_browser.py --browser $Chrome
python -B tools/events/matrix.py $Cli $Ruvis --case Keyboard --case CompositionKeys --case CompositionCancel --case Form
```

浏览器用真实按键和 CDP 预编辑指令输入 ni 并提交“你”，对照组保留默认行为，
另一组同时取消预编辑期间的 keydown 与 keyup。两组都检查组合开始和结束的相对顺序、
焦点和最终文本。宿主的 CompositionCancel 场景还在提交后与下一次按键后分别读取输入值。
该对照不覆盖系统候选窗口或平台输入法对实体键的拦截。

Rust 监听内的 `WebElement::click()` 返回 `()`，与 `Tasks::dispatch_event` 按调用顺序处理。
[直接点击用例](../tools/events/DirectClick.rv) 中的两条顶层 `node.click();` 由编译器分段执行，
每次都在嵌套点击结束后继续。[分支用例](../tools/events/BranchClick.rv) 覆盖条件分支及返回外层后的执行顺序。适用范围见[事件标准](events-standard.zh-CN.md)。
[组件事件回归](../tools/events/EmitClickChild.rv) 检查嵌套点击后的单次和批量返回，以及原始指针事件的父级取消。
未分段的可变回调返回后才会执行嵌套点击，紧随调用的读取不能假定点击已经完成。
需要在返回外层事件前检查结果时参考 [ClickOrder.rv](../tools/events/ClickOrder.rv)。

```rust
let live = node.clone();
tasks.click(&node, move |state, result| {
    if result.is_ok() {
        state.selected = live.checked().unwrap_or(false);
    }
})?;
```

外层返回值表示请求是否登记成功。续调中的 `Ok(())` 表示 HTML 点击流程已结束，
包括取消后恢复和禁用时跳过激活。过期句柄返回 `WebError::Disconnected`。
续调重新借用原组件状态，组件已卸载时不会将它交给同名新实例。

### Rust 元素触发表单按钮

通过 WebElement::click() 激活原生提交或重置按钮时，宿主在未取消的 click 之后执行与模板共用的表单算法。原生按钮被禁用、点击取消或目标已卸载时，不执行表单默认动作。提交按原有表单归属校验控件，允许 invalid 处理器阻止该字段的焦点转移。提交未取消才收集数据。reset 跳过必填校验。重入保护覆盖整次按钮激活。

使用 tools/events/matrix.py 的 WebFormClick、WebFormData 和 ActivationForm 检查方法监听器、原生 Rust 和模板路径。tools/events/web_form_click.py 使用相同的 activationform.json 驱动浏览器 HTML 表单，检查事件日志和无效控件焦点。通过这些场景只说明外层下一个监听器运行前已执行嵌套激活。裸 `node.click()` 返回 `()`。对编译器能追踪的活动监听器，后续语句可读取点击结果。其他 Rust 回调可用 `tasks.click` 区分入队与激活结束。
## 脚本控件激活的离线对照

用 python -B tools/events/choice_listeners.py --browser CHROME --vue VUE_GLOBAL_PROD_JS，传入本机浏览器和本地 Vue 全局脚本。对照重用 DispatchChoiceJS.rv 与 DispatchRadioJS.rv 的监听函数和矩阵断言。原生 HTML 显式连接 change 模型更新，Vue 直接编译模板。报告位于 target/event-matrix/choice-listeners.json。该测试覆盖取消回滚、重复激活和模型时序，不能代替真实输入法或受信任指针测试。


### Vue 按键名称与取消

`@keyup.page-down.prevent` 匹配 `PageDown` 和 `page-down`，不匹配 `Pagedown`。
Vue 先将事件键名按大写字母边界转换为短横线小写，再与修饰符本身及其别名逐一比较。
Rust 先判断键名，再应用 prevent。未匹配的事件不会因此取消。
`tools/events/key_filters.py` 在离线浏览器中编译真实 Vue 模板，逐项检查调用次数、
`defaultPrevented` 和 `dispatchEvent` 返回值。Rust 测试使用同一份 27 项数据。
`matrix.py --case KeyNames` 另验 JS 与 TS 的两种引擎和两种宿主模式。
这些合成事件能检验非常规键名，真实按键与输入法仍由各自场景验收。

### 监听器内的指针捕获

Rust 监听器和定时回调都用 WebElement 的 set_pointer_capture、has_pointer_capture、release_pointer_capture 操作同一条指针流。设置与释放的布尔返回值表示请求是否成功。用 has_pointer_capture 检查待生效的持有者。设置捕获不会把正在派发的按下事件移交其他元素。后续指针事件按捕获规则转发，释放或取消后自动清理。重挂同名元素不会继承旧实例的捕获。

验收时分别记录监听内请求、跨帧捕获、触摸隐式捕获、显式释放和旧引用失效。指针捕获与 HTML 禁用控件的兼容鼠标事件路径分别判断。改写响应式状态后要以已提交的禁用属性为准。
