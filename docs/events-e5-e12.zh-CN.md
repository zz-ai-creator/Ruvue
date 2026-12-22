# Ruvue DOM 事件与 Vue 组件通信标准 · E5–E12

本规范是实现和验收目标。与 E0–E4 冲突时以本文为准。代码基线为本地 main e297020 及当前联调改动，Ruvis 9d0dc58。目标语法须经实际宿主验证后才进入支持清单。Rust 裸方法使用 Event 或对应事件类型。需要异步保留公共字段时显式调用 e.snapshot()。旧 EventSnapshot 参数已退出模板。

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

## Rufluent 首批迁移合同

- RText 具名排版入口共享一个实现，直接转发默认插槽。RButton 的原生 click 由单根 button 透传。除非组件确实声明并发送 click，否则不消费该监听。禁止额外合成点击。disabled 处理在框架层完成。
- 输入控件使用原生 input 通知编辑，使用原生 change 通知提交。v-model 使用 update:modelValue。组件可另行声明自定义事件并同步转发原始 InputEvent 和数据，原始 type 仍为 input。禁止把失焦 change 提前冒充 input，禁止在原始事件结束后构造可取消副本。
- Rust 组件声明的事件优先于根节点监听透传。首个参数为同步转发的 DOM 事件时，.prevent 和 .stop 在父级处理函数执行前作用于原始事件。组件未发送时不执行修饰符，也不消耗 .once。仅含业务数据的事件不接受这两个修饰符。
- 模板可用 @keyup.space="!$event.defaultPrevented && $event.currentTarget.click()" 显式激活当前元素。祖先已取消本次键盘事件时跳过。该模板操作不改变原生链接的默认键盘行为。脚本主动派发的 KeyboardEvent 也按相同守卫执行。TemplateDispatch 验证取消与放行两条路径，放行时在原 Worker 内同步派发不受信任的 PointerEvent，pointerId 为 -1。DispatchChoice 另验收复选框的预激活、取消回滚、input 与 change 顺序以及模型更新。DispatchRadio 对照同组两个选项在监听期间及取消后的选中状态，重复选择当前项时只派发 click。浏览器对照在组件挂载完成后执行，避开 Vue 同毫秒注册监听时的时间戳过滤。合成表单提交与链接导航仍需独立验收。
- 验收轨迹为输入 A、B 分别收到 input 和一次组件 change，数据为 A、AB。失焦原生 change 一次。只读无文本修改通知，程序赋值不伪造输入，IME 合成及 .lazy 独立验证。原生 input 不可取消，阻止可取消的 beforeinput 后不得写入或发 input。复选框先预激活，click 取消回滚。组件声明 emits 的监听从透传属性排除，未声明监听按 Vue 单根与多根规则处理。

## 里程碑及合入条件

|阶段|交付与必须通过的测试|
|---|---|
|E5|统一 EventTarget、Event、CustomEvent、监听身份、移除、信号、路径及同步派发。覆盖重入、卸载、阶段和取消。|
|E6|Rust 活事件、类型化字段、目标引用、同步控制和显式快照。验证取消先于默认动作、身份与失效。|
|E7|HTML 控件与 Ruvis 输入联验。覆盖键盘、指针、焦点、IME、表单、禁用、选择、滚动、拖放和剪贴板。|
|E8|Vue 方法、内联调用、简写、动态名、对象和有序修饰符，覆盖列表重排、热更新及诊断。|
|E9|组件 emits、同步转发、透传、模型与插槽。Rufluent 首批阻塞优先穿插 E5–E9。|
|E10|Rust、QuickJS、V8 行为对照，更新类型声明、CLI 清单及机器可读文档。|
|E11|Chrome 原生与 React 对照、Rufluent 交互与视觉，保留阈值。测无监听、深路径、热事件、分配、重入和热更新，报告 P50/P95 及实际后端。|
|E12|迁移全部调用方及示例、删除冲突接口和旧别名、双语文档、架构性能复审、完整回归及未覆盖列表。|

验收区分已通过、失败、未测。固定源码、宿主、浏览器、主题及 DPR。禁止改变样本或放宽断言。每个接口以编译、真实事件和负例验证，不能仅根据生成源码宣称支持。

## 本轮交付与 Rust-first 复审

联验使用 Windows 本地 Ruvue e297020 加本轮工作树、Ruvis f6d12d4 源码。完整支持范围以生成的事件清单和实际用例为准。各阶段的目标不代表所有浏览器行为已经逐项验收。

### 组件迁移入口

对照 [LiveField](../tools/events/LiveField.rv) 和 [LiveParent](../tools/events/LiveParent.rv)。组件在 beforeinput 同步转发 Editing(InputEvent)，父级可以阻止 X。真实 input 发生后转发 Change(InputEvent, String)，父级读取 A、AB 和原生 currentTarget。第二参数为字符串，尚无任意结构体跨包 ABI。组件 change 不会改写原生 type，也不会触发第二轮 DOM 冒泡。跨包元数据 rustAbi.eventObjects 中 change 对应 [0, "InputEvent"]，下标从零开始。

普通按钮可用 @click="save" 与 fn save(&mut self, e: PointerEvent)。无参数调用写 @click="save()"。脚本使用 event.preventDefault()，Rust 使用 e.prevent_default()。在监听返回前完成控制操作。后续任务显式保留 e.snapshot() 返回的可选快照，不能继续控制原事件。不要在同步处理器中等待下一帧。

### 生命周期和线程

- E5–E6 的 Router 负责事件身份、逻辑路径、监听快照、取消与信号移除。CustomEvent 的 detail 在本线程保留原类型。模板 Rust 类型表由编译器统一输出，包含 15 种接口。事件目标只公开派发时可读取的字段和元素身份，不提供任意 DOM 树修改。
- E7–E9 的 UI 线程构造监听帧，Worker 在同步作用域中借用组件状态，返回控制结果后再执行下一监听与默认动作。作用域退出清空 currentTarget、阶段和路径。对重新挂载的组件校验已发布代次。Router 支持不同事件嵌套，同一 Worker 的可变状态重借会被拒绝。组件转发沿用当前事件，不把原生句柄或借用跨线程发送。更新表单条目和自定义复制内容分别由同步返回值提交。生成的 DragEvent 在 dragstart 可写，dragover 只读类型并可协商操作，drop 可读字符串。原生文件路径不跨线程。
- E10 的 Rust 模型路径不依赖脚本 VM。脚本接收字段投影及限时有效的控制方法。同步控制已做双引擎验证。完整浏览器原型链、任意异步回调均未据此验收。同次派发的脚本回调共享事件和路径节点身份。受信标记未开放给脚本伪造。
- E11–E12 的主要成本来自同步等待和深路径复制。每个需要同步决策的生成监听有一次往返，用户代码阻塞会拖慢 UI。后续优化应先测连续 pointermove 与 wheel 的排队长尾，再考虑复用不可变路径。不得为了批处理跨越监听移除、立即停止、取消或默认动作边界。

### 性能与验收

Release 路由微测取 101 组，每组 100 次的平均耗时，单位为纳秒。机器同时有构建任务。表中分位数不代表单次延迟或端到端帧率。

|路径深度|无监听 P50 / P95|同步 Worker P50 / P95|
|---|---|---|
|1|145 / 163|11490 / 14038|
|32|1729 / 1841|16882 / 20192|

独立分配探针每组 1000 次。深度 1 的无监听、本地监听、嵌套、创建活事件帧分别为 1、1、4、3 次分配，32、32、72、101 字节。深度 32 分别为 256、256、520、2309 字节，含路径扩容。此探针不含 Worker、VM、布局或绘制。日志目录为本地忽略区 target/rf-probe，perf8.log 与 alloc.log 为本轮开发中测量，未经独占硬件复测。

- matrix8.log 包含 8 个场景、80 个宿主组合、860 步。覆盖 Rust 动态与静态、JS 和 TS 分别配 QuickJS 和 V8 的共享及编译宿主。补齐表单和剪贴板接口后，matrix12.log 重新验证 LiveControl 十条路径。library12.log 验证独立 Cargo 包 30 步及活事件双宿主各 5 步，包含导出类型断言。原生适配器联验 18 项通过，未写系统剪贴板。
- Chrome 159 独立探针 30/33 通过。保留 submit.composed、模拟 DPR 1.25 的滚轮位移、伪元素动画取消时间三个差异。滚轮使用进程缩放的附加对照通过，不能替代模拟缩放原结果。Vue 3.5.22 组件发射对照通过。Rufluent 仍暂停，早期对照不能计为新接口消费验收。
- 复跑时先构建 ruvue-cli，将 RUVIS_PATH 指向本地 Ruvis 的 crates/ruvis。使用 tools/events/matrix.py 的 --case LiveControl 和 tools/check-rust-library.py 的 --composition。其余浏览器与原生步骤见 [事件测试说明](../tools/events/README.md)。

### 受控组件补验

[ControlledField](../tools/events/ControlledField.rv) 使用 Models.model_value 和独立的 Change(InputEvent, String)。[父级](../tools/events/ControlledParent.rv) 通过 v-model 接收值，@change 接收该次编辑的事件与数据，外层 div 的 @change 只监听失焦提交。监听不需要编译时看到组件内部的 input。JS 及 TS 共用此事件顺序。TS 使用 defineEmits 的命名元组，运行时核对活动对象与接口。仅有 type 字段的对象无法通过。启用组件跟踪时活动事件参数只记录类型，其余显式值参数仍可能含敏感文本，验收需使用合成数据。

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

### 脚本监听注册和移除

按 [DOM EventTarget](https://dom.spec.whatwg.org/#interface-eventtarget) 与 [Web IDL 字典转换](https://webidl.spec.whatwg.org/#es-dictionary)，脚本注册和移除监听均返回 `undefined`，类型声明为 `void`。不要依据返回值判断是否注册。元素监听支持函数、带 `handleEvent` 的对象和空回调。注册时依次转换 `capture`、`once`、`passive`、`signal`，移除时仅读取 `capture`。重复注册也先转换参数。主动派发返回的布尔值表示取消状态，不能作为是否存在监听器的判断。

运行 `python tools/events/dispatch_browser.py --browser <Chrome可执行文件>` 复用 DispatchJS 的处理器与场景。Chrome 159.0.8154.113 的原生 HTML 与 Vue 均连续两次得到 `Order CRTB`。DispatchJS 和 DispatchTS 在 QuickJS、V8 的共享与编译宿主分别运行相同断言。对象监听回调绑定、移除、嵌套派发、取消、重新派发和派发后路径清空均纳入本组。参数转换顺序与无效回调检查由 `tools/web-bindings.cjs` 单独覆盖。

### 非元素目标的脚本通知

窗口尺寸变化与信号取消派发 `Event`，窗口焦点变化派发 `FocusEvent`，媒体查询匹配变化派发 `MediaQueryListEvent`。文档的可见性通知使用 `Event`。组件时钟仍按宿主通知触发。每个目标上的捕获监听先执行，非捕获监听随后执行，两者的 `eventPhase` 都为 `AT_TARGET`。同一通知的监听共享对象，支持对象回调、按 capture 区分注册、移除、once、信号取消和立即停止。保留的引用在回调结束后可读 target，但 currentTarget 为 null、阶段为 NONE、路径为空。

- `tools/events/target_browser.py --browser <Chrome可执行文件>` 记录原生窗口 resize、媒体查询 change、信号 abort 的类型、来源、路径及派发结束后的状态。Chrome 159.0.8154.113 的原生 resize 在回调结束后仍保留窗口、阶段 2 和单项路径。Ruvue 对三者均执行 [DOM 派发清理](https://dom.spec.whatwg.org/#concept-event-dispatch)，该差异独立记录。
- `tools/events/matrix.py <CLI> <Ruvis> --case LocalTargets --case Dispatch` 复测 JS、TS，QuickJS、V8，共享及编译宿主。LocalTargets 通过两次实际视口变化检查 resize 和媒体事件，Dispatch 在取消信号上检查监听次序、回调身份及立即停止。文档可见性由 `tools/web-bindings.cjs` 的受控环境验证。
- 脚本主动派发支持元素、Document、Window 和 MediaQueryList。元素按 Rust 逻辑树传播后经 Document 到 Window，load 在 Document 截止。捕获按反向路径执行。LocalTargets 与 Dispatch 验证同一绑定作用域内的取消、重派发和路径清理。AbortSignal 支持主动派发，手动发送 abort 不会触发取消算法或改变 aborted。控制器取消后仍可重派发，监听按 once、显式移除和组件释放规则清理。平台输入跨作用域的全局监听尚未纳入本组。

### 联验与未完成记录

- cli54 与 b98140d 的 joint54.log 覆盖 46 条宿主路径、358 个场景步骤，QuickJS 和 V8 各拒绝一次伪造的输入事件。涵盖拖动取消、组合输入取消、换行、透传、重复插槽、显式模型与受控输入。Rust 的静态与动态宿主分开计数。
- cli55 与 2b3c739 在四档分隔线对照中均为零差。cli57 的 OptionalName 和 OptionalRange 在两个 Rust 宿主各通过 4 和 9 步。进度条八组各 20 步，320 个确定值区域零差，40 个无值区域仍有差异，最大通道差 8。对应原始报告位于本地 target/rf-probe/badge55/target/rust/dividers-5eqrv19o 和 badge57/target/rust/progress-uhifoh73。
- 监听是否可异步收尾须基于回调身份和本轮调用顺序判断。once 在回调前注销，只统计剩余监听会将后续监听误认为当前监听。event_target 的 once_removal 测试覆盖首次取消、后续读取和再次派发。
- Rust Router 的自定义事件与脚本主动派发分别验收。脚本通过 `ruvue/host` 导入 `Event` 和 `CustomEvent`，类型入口见 [dispatch.d.ts](../types/dispatch.d.ts)。`el.dispatchEvent(event)` 同步调用同一 Worker 的元素监听器，使用 Rust 逻辑路径和相位顺序。事件的 `detail` 留在原 VM，支持引用身份和嵌套派发。无平台默认动作，`isTrusted` 为 false。同一 Worker 内的脚本模板方法与元素监听器接收同一事件对象。模板在每个阶段按 Rust Router 的存活令牌领取监听，先消费 once 再执行修饰符，随后直接在 VM 中调用方法。TemplateDispatch 验证合成键盘和鼠标事件的按键、组合键、精确匹配、按钮过滤、祖先捕获、目标取消、脚本注册以及第二次原生点击。同一作用域内的 Document 和 Window 已由主动派发测试覆盖，跨 Worker 派发仍未覆盖。MixedOrder 通过同一元素的模板动态名与命令式监听交错测试。原始 click 先注册模板，切到 pointerdown 后再切回 click，重新绑定的模板排在已有命令式监听之后。主动派发与指针按下、释放均按各自事件的注册顺序执行。平台输入的脚本 WebElement.addEventListener 与模板监听在 Rust Router 的同一派发中同步执行。PlatformListener 检查 click 捕获、目标和冒泡的取消状态、once 与 passive，以及 beforeinput 取消写入、立即停止和后续输入。Rust 端通过 EventNotice 拉取的通知只用于事后观察，无法取消已经完成的默认动作。浏览器差异与最终统一回归仍需核验。


### 单向选择与合成派发复审

`<select :value="selected">` 允许读取 Rust 字符串字段和返回
`Option<String>` 的只读方法。缺省时取最后一个带 selected 的选项，
否则取首个可用选项。显式空串可以选中空值项。用户改变选择时依次发出
input 和 change，监听器读取提议值，父级未接受时恢复投影。v-model
另有目标阶段的模型写入。当前限静态、值唯一的单选项，动态替换选项待验。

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

### Rust 组件的定时动作

`tasks.after_action("spin", 100, "repeat")` 在组件实例上安排一次延迟调用。
`fn repeat(&mut self, props: &Props, tasks: &mut Tasks<Self>) -> Vec<Emit>`
读取执行时的属性，返回值走组件通信路径。它可以再次安排同名任务。
同一个实例内同键替换，`tasks.cancel("spin")` 和卸载均取消等待中的调用。
方法必须是无需调用方传参的组件动作。未知方法或依赖原始事件的方法返回
`TaskError::Unavailable`，保留原定时器。定时动作不创建 DOM 事件，也不能延长
原事件的取消期限。双宿主用例见 `tools/events/TaskParent.rv`。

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


### E9 与 E10 联验补充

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

脚本事件的 isTrusted 为 false。监听器可以取消派发，脚本派发不会触发系统输入、导航或其他原生默认动作。

### 构造参数与动态监听验收

`PlatformListener` 按基类在前、同层字典成员按名称排序的顺序读取支持的参数，覆盖只读属性、整数截断与回绕、单精度压力值、有限双精度坐标、可空输入文本、非法 Symbol 和对象引用。传入的窗口、元素和事件数据对象用弱引用标识来源，普通对象不能伪装为宿主对象。未实现完整的浏览器 Window、FormData 或 DataTransfer 构造环境。

`python tools/events/mixed_order.py --browser <chrome>` 提取 JS 夹具中的真实处理函数，和 Vue 3.5.22 比较 19 步的六次日志。用 `matrix.py` 的 `--case MixedOrder` 在两个脚本引擎的开发和编译宿主重复 JS、TS 两组。Chrome 159 的六次日志与八条宿主路径一致。该用例不验证跨 Worker 注册顺序。

### 菜单委托与回调期间的焦点

原生 button 可声明 menuitem。菜单祖先监听冒泡 click 时保留 menu 语义，键盘顺序仍按逻辑树与 tabindex 决定。getAttribute("role") 只读取作者显式声明的值，属性名忽略 ASCII 大小写。MenuDelegate 同时验证键盘激活、禁用项和悬停聚焦。

原生输入回调占用场景期间，监听器提交的 focus 请求按顺序记录实例与事件节点。宿主恢复可变访问后重新检查身份，调用保留输入方式的聚焦操作并同步焦点事件。监听器按最近一次挂载状态拒绝原生禁用和隐藏目标，保留仅 aria-disabled 的可聚焦控件。此时 activeElement 读取最后一个通过初筛的请求。原生场景在提交时复核焦点资格。对监听器发起的聚焦操作，宿主在每个焦点事件派发结束后先处理新请求，再继续原流程。重定向成功后跳过被打断目标尚未派发的 focus 和 focusin，原节点仍收到 focusout，已失效的 relatedTarget 置空。每批最多追加 1024 个重定向请求，超出时输出诊断并丢弃超额请求。

RedirectFocus 将 blur、focusout、focus、focusin 四个阶段分别与 Chrome 中的 Vue 模板对照。此用例验证事件之间的顺序和最终焦点。同一处理器调用 focus() 后的下一行代码、同一事件的后续监听器和原生只读回调内的操作仍可能先于嵌套焦点事件执行。

MenuDelegate 与 menu_focus.py 使用同一份 Vue 监听器核对连续请求。初始聚焦 Copy，指针移入后依次请求 Delete、Copy、Delete、Delete，再尝试禁用及隐藏目标。Chrome 159 记录四次实际聚焦，含初始 Copy。每次从 Copy 切换到 Delete，blur 和 focusout 均读不到带 ID 的活动控件，focus 和 focusin 均读到 Delete。此检查不区分浏览器的 body 与宿主的空引用，也不证明事件在 focus() 返回前派发完毕。

当渲染器声明 focus-eligibility=1，宿主在同步逻辑树时查询程序聚焦资格。内层模态打开时，向外层触发器和主窗口按钮调用 focus() 均不得改变 activeElement。判断不依赖 Tab 顺序，保留 tabindex=-1 的程序聚焦。缺少该能力时仅能提前排除隐藏和禁用目标，模态范围由提交时的原生调用复核，回调内读值可能提前变化。

DetachedFocus 按实例身份验证卸载后的引用。旧引用在节点移除和同 ID 节点重新挂载后均为断开状态，不能转交焦点。此用例跨两次视图提交，未覆盖同一监听器内嵌套卸载。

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
