# Ruvue 元素与事件标准

**状态为设计规范，尚未实施。** 基线为 Ruvue 5c5b6fc。本文规定新接口及验收条件。当前可运行范围查 [CLI 能力清单](reference/capabilities.json)。以下示例是目标语法。

后续事件升级以 [E5–E12 统一事件标准](events-e5-e12.zh-CN.md) 为准。

## 规范优先级

1. HTML 决定元素语义、属性适用范围、默认行为与激活算法。事件路径、接口、输入设备及样式分别遵循 DOM、UI Events、Pointer Events、Input Events 和 CSS。存在标准能力时，采用原名称、值域、时序及错误行为。
2. Vue 3 只提供声明、绑定、条件、循环、组件和事件处理的模板语法。模板糖展开后必须保留第一层行为。冲突时以第一层为准。
3. 没有 Web 对应物的桌面窗口、GPU、Drawing、虚拟行池、宿主诊断归独立 Rust 宿主 API。不能把它们伪装成 HTML 事件或作为使用标准功能的前置条件。Ruvis 内部名称不受模板命名约束。

这是一次破坏性重设计。删除旧语义及专用语法，不提供旧模式、别名、自动探测、按参数个数切换或静默改写。标准本身规定的别名仍按标准支持。未实现的标准行为必须诊断。禁止通过组件库、样本、样式或伪造角色补偿。

## 标准事件集

这是面向 Ruvue 原生 UI 的首批范围。每个名称均指原生事件类型，模板写作 `@类型` 或 `v-on:类型`。阶段决定实现顺序，不改变语义。接口派生字段按各自规范，表中只列验收重点。

| 阶段 | 事件族及完整名称 | 接口与约束 |
|---|---|---|
| E1 | click、auxclick、dblclick、contextmenu | click 支持键盘和辅助技术激活。dblclick 按原生双击顺序，不能吞掉第二次 click。右键菜单也可来自键盘 |
| E1 | pointerdown、pointermove、pointerup、pointercancel、pointerover、pointerout、pointerenter、pointerleave、gotpointercapture、lostpointercapture | PointerEvent，区分指针身份、主指针、捕获和命中。enter/leave 不冒泡 |
| E1 | mousedown、mousemove、mouseup、mouseover、mouseout、mouseenter、mouseleave、wheel | MouseEvent / WheelEvent。兼容鼠标事件按 Pointer Events 规则派发，禁止每个指针事件机械复制。wheel 保留 deltaMode |
| E1 | keydown、keyup | KeyboardEvent，key、code、location、repeat、isComposing、修饰键。保留系统保留键边界 |
| E1 | focus、blur、focusin、focusout | FocusEvent，relatedTarget 可空。前两者不冒泡，后两者冒泡 |
| E1 | scroll、scrollend | 元素滚动位置实际改变后通知，元素 scroll 不冒泡。滚轮、键盘、拖动滑块及程序滚动均覆盖。没有位移不发 scrollend |
| E2 | beforeinput、input、change | 文本编辑按 InputEvent，非文本 input 可为 Event，change 是提交语义。按输入类型决定能否取消 |
| E2 | compositionstart、compositionupdate、compositionend | CompositionEvent。保留组合态、候选提交和取消，禁止把按键直接等同文字输入 |
| E2 | select、selectionchange、copy、cut、paste | 区分控件与文档选区、ClipboardEvent 数据及平台权限 |
| E2 | submit、reset、invalid、formdata | SubmitEvent.submitter、表单归属、约束验证、默认操作。invalid 不冒泡。没有真实表单数据构造阶段时不宣称支持 formdata |
| E3 | beforetoggle、toggle、cancel、close | ToggleEvent 用于 popover、dialog 和 details 的适用步骤。details 仅 toggle。dialog 的关闭请求可触发 cancel，close 在关闭后通知 |
| E3 | dragstart、drag、dragenter、dragover、dragleave、drop、dragend | DragEvent + DataTransfer。按源和目标分别派发，遵守数据访问阶段和 dropEffect。阻止 dragstart 则不发 dragend。启动后 Esc 取消发 dragend，dropEffect 为 none，不发 drop |
| E4 | load、error、abort、resize | 只对规范定义的目标开放。图片加载与窗口 resize 分开。普通元素尺寸变化走 ResizeObserver。窗口 resize 是普通 Event，无 detail，不冒泡且不可取消 |
| E4 | transitionrun、transitionstart、transitionend、transitioncancel、animationstart、animationiteration、animationend、animationcancel | 按属性或动画实例报告名称、elapsedTime 和 pseudoElement。中断不能补发成功结束 |

范围外能力另行提案，包括媒体、页面导航、Touch Events、pointerrawupdate 和浏览器文档生命周期。不得用宿主窗口关闭代替页面卸载。不新增过时的 keypress、mousewheel 或 DOM 变更事件。

## 派发和对象契约（E0）

- 以投影后实际元素建立事件路径，在开始派发时冻结。按捕获、目标、冒泡顺序执行，目标上的捕获监听先执行。非冒泡不等于不可捕获。按事件类型和触发算法定义 bubbles、cancelable、composed，不能统一设置。组件、slot 和虚拟行不自动成为额外 DOM 祖先。
- 统一提供 type、target、currentTarget、eventPhase、timeStamp、bubbles、cancelable、defaultPrevented、composed、isTrusted、composedPath() 及 preventDefault()、stopPropagation()、stopImmediatePropagation()。区分默认动作与传播。passive 或不可取消事件的 preventDefault 无效。处理器返回 false 不隐式取消。派发结束后 currentTarget 为空，禁止持久化原生句柄作为元素身份。
- 元素对象按类型暴露 id、value、checked、selectedOptions、scrollTop、scrollLeft 等真实属性。target 是事件来源，currentTarget 是监听所在元素。以实例和代次校验重挂，旧引用失效。组件 ref 指向公开实例，原生元素 ref 指向元素。不得把访问性标签当 ID。
- 鼠标、指针和拖放提供 clientX/Y、screenX/Y、pageX/Y、offsetX/Y、button、buttons、ctrlKey、shiftKey、altKey、metaKey 等适用字段。客户区坐标为 CSS 像素，DPI 只换算一次。按接口保留精度，仅 PointerEvent 支持分数时，click、auxclick、contextmenu 坐标向下取整，覆盖负值。movementX/Y 按相邻事件定义，不代表累计位移。x/y 仅按 MouseEvent 标准别名处理。不得虚构屏幕位置或未采集的修饰键。
- 指针另含 pointerId、pointerType、isPrimary、pressure、width、height 等。按规范提供 setPointerCapture、releasePointerCapture、hasPointerCapture。捕获改变后续目标，按规范处理隐式释放、取消、失焦和元素移除。pointer-events、touch-action、user-select 分别负责命中、直接操纵和选区。
- 默认动作遵守对应 HTML 算法，包括 checkbox 的预激活及取消回滚、label 转发、链接导航、表单提交、焦点和滚动。不能统一延后到派发末尾才改状态。区分 disabled、readonly、inert、hidden、aria-disabled 和 tabindex，ARIA 不自动实现行为。
- Rust 核心持有路由、同步取消和默认动作。JS/TS 使用同一事件描述。声明式修饰符可预编译到同步路径。脚本内动态取消必须在默认动作决定前生效，异步通知无法履约时阻止该能力发布。不得阻塞 UI 线程等待依赖 UI 的回调。纯 Rust 无 VM 依赖。

## Vue 模板层

- `v-on:click="handle"` 等价于 `@click="handle"`。原生方法处理器接收事件，内联调用只传显式参数，原生监听的 `$event` 指向事件对象。无参动作写 `@click="save()"`。支持对象属性读取与循环局部变量组合。动态事件名 `v-on:[name]` 和对象形式 `v-on="listeners"` 服从同一注册表。
- 按书写顺序执行 .stop、.prevent、.self。区分 .prevent.self 和 .self.prevent。支持 .capture、.once、.passive，拒绝 .passive.prevent。once 在调用包装器前消耗，即使键筛选失败也不重试，重入不得再次触发。键筛选按 KeyboardEvent.key 和 Vue 键别名，包括 .enter、.tab、.delete、.esc、.space、方向键。支持 .ctrl、.alt、.shift、.meta、.exact 和鼠标键 .left、.middle、.right。区分按键过滤及鼠标按钮过滤。
- `v-model` 按元素类型展开。文本和 textarea 用 value/input，.lazy 用 change，组合期间不提前提交。checkbox、radio 使用 checked/change，select 使用 value/change，保留数组、多选、修饰符和选项值语义。程序写入不伪造用户 input/change。文件输入禁止 v-model，通过 files 读取，value 只能赋空字符串清空且不发用户事件，非空赋值触发 InvalidStateError。组件使用 modelValue 和 update:modelValue 或具名模型。组件 emit 传业务参数，不沿 DOM 冒泡，未声明监听按 Vue 根元素透传规则处理。
- `v-if` 控制挂载，`v-show` 控制 display，`:hidden` 是 HTML 属性绑定。原生布尔属性按存在性解释，ARIA 的 false 是字符串值。保留原标签及 CSS、可访问树语义。

以下两段以相同模板表达相同意图。Rust 采用投影后的强类型实参，TS 保留原始事件类型。函数片段仅说明接口形状。

~~~html
<input :value="draft" @input="edit($event.target.value)">
<div @pointerdown="begin($event)" @pointermove="moveBox($event)"
     @pointerup="finish($event)" @pointercancel="cancel()"
     @lostpointercapture="cancel()" @contextmenu.prevent="menu($event.clientX, $event.clientY)"></div>
~~~

~~~html
<script lang="rust">
fn edit(state: &mut State, value: String) { state.draft = value; }
</script>
<script lang="ts">
function edit(value: string) { draft.value = value }
</script>
~~~

两种脚本择一。begin 通过 currentTarget 捕获 pointerId，保存起点。finish 清空活动指针并提交一次，cancel 只回滚仍活动的框选。不能在正常释放后的 lostpointercapture 撤销已完成操作。

## 旧实现的处置

| 基线用法或缺口 | 唯一目标契约 |
|---|---|
| `@input="edit($event)"` 将事件当字符串，change 传裸值 | 删除标量事件。读取 `$event.target.value`、`checked` 或 `selectedOptions`，需要双向状态时用 v-model |
| 行点击传 item.id、修饰键，右键传 x/y | 保留标准字段语义。首选 `@contextmenu.prevent="menu(item.id,$event.clientX,$event.clientY)"`。不要求伪造 role=button 才能监听 |
| 普通拖动 `@drag` 传 dx/dy，`@dragend` 负责提交，`@dragcancel` 回滚 | 删除累计位移字段及 dragcancel。列宽调整、框选采用 pointer 族和捕获。文件跨栏采用 draggable、dragstart、dragover.prevent、drop 和 dragend。源端 dragend 不执行目标操作 |
| pointerenter 或 focus 额外传提示是否可见 | 删除附加布尔参数。状态由应用模型或标准打开状态查询提供 |
| `@viewport` 七参、`@layout`、scrollbars、windowing | 从 HTML 事件和属性表移出。滚动用 scroll，尺寸用 ResizeObserver，交叉可见性用 IntersectionObserver，虚拟化和行池统计归独立宿主 API。不能用观察器推断精确挂载行数 |
| `native-ref`、专用焦点和滚动指令 | 用 Vue ref 取得元素后调用 focus、blur、scrollTo、scrollIntoView。列表按业务键定位留给数据源 |
| 自定义 switch、可点击 div 及角色触发行为 | 使用 checkbox 配 role=switch 或语义按钮与正确的 ARIA 状态。普通 div 可监听，不自动获得按钮键盘行为 |
| 强制 dialog + v-model、邻接触发器、属性宽高 | 非模态用 open、:open 或 show()，模态用 showModal()，关闭用 close() 或 requestClose()。尺寸交给 CSS，单独设置 open 不产生模态 |
| 仅 dialog 可作 popover、`@close` 统一处理浮层 | 按适用范围实现 popover、popovertarget、popovertargetaction、showPopover/hidePopover/togglePopover、:popover-open。区分 auto、manual、hint。打开前可取消，关闭前不可取消。浮层用 beforetoggle/toggle，dialog 保留自身 cancel/close |
| details 仅初值或私有状态、手写折叠发射 | details/summary、open、:open、name 分组及 toggle。连续状态变化按规范合并通知 |
| 桌面 Wake、消息票号、帧请求、图形拾取 | 保留宿主职责，移出 HTML 契约。独立能力不得覆盖标准同名事件 |

hidden、inert、tabindex、contenteditable、draggable、popover 按 HTML 定义的适用范围和枚举规则实现。尤其处理 contenteditable 的继承和编辑宿主、draggable 的 true/false/auto 行为。禁止把所有属性降为布尔开关。

## E0 交付里程碑

每项须有可执行测试。先交付独立核心与编译契约，后续阶段接入具体事件源。当前可用能力和设计清单分开查询。不得把仅完成内核的事件列为模板已支持。

| 阶段 | 交付和退出条件 |
|---|---|
| E0.0 | 68 项唯一注册表，按目标、接口、传播、取消条件、依赖和阶段分类。检查重复、未知名和过时名称 |
| E0.1 | Rust 事件借用与强类型载荷。数据可复制，派发权限不得逃逸。元素含代次，卸载后失效。编译失败样例证明生命周期 |
| E0.2 | 固定路径，同步捕获、目标、冒泡、阻止默认操作、once、passive、重入和卸载。记录顺序及取消结果 |
| E0.3 | 原生监听和组件 emit 分离。方法引用接收全部参数，显式调用只传所写表达式。动态事件换绑前验证接口，失败解除旧监听并报告源码位置 |
| E0.4 | CLI 和机器清单、类型及参考文档同源生成，逐项测试编号、状态和引擎边界可查。静态与 RVUI 复审后暂停 |

组件 emit('select', 42, true) 的方法引用接收两个参数，内联 handle($event) 仅接收 42。声明过的组件事件不可再次透传至根。Rust 无参动作明确写 increment()，禁止根据参数个数改变事件含义。动态名字不能证明类型时要求公共事件或显式收窄。指针捕获须在 E1 验证活动指针和目标代次，失败显式返回错误。

## 实施与验收

1. **E0** 建立唯一事件表。每项包含适用目标、事件接口、字段类型及单位、传播与可取消条件、默认动作、信任来源、所需 Ruvis 能力、实现状态和测试编号。从表生成编译诊断、CLI JSON、Rust 类型、TS 声明和文档。同步删除旧特性分支及示例。先验证嵌套传播、监听移除、重入和取消。
2. **E1** 接通指针捕获、鼠标、键盘、焦点和滚动。Ruvis 核对逐指针原始事件、全程修饰键、捕获切换与取消、滚动终止。Ruvue 负责坐标、路由与默认动作。以空白框选、滚动中跨边界、列宽拖动、虚拟行重排、双击和键盘菜单验收。框选起点按 client 坐标与当前滚动换算内容坐标，不引入 startX/Y。
3. **E2** 接通表单与编辑事件。覆盖中文 IME、Unicode 选区、只读与禁用、受控拒绝、复选框回滚、表单验证和剪贴板权限。对照 v-model 展开版本。
4. **E3** 实现标准拖放、浮层和折叠。验证取消 drop、源目标分离、Esc、外击、焦点恢复、动态移除和事件合并。另测非相邻触发器与普通 div 浮层。
5. **E4** 接通资源、窗口、观察器及 CSS 动画事件。复核时序、取消、减弱动态及卸载。完成旧入口清退扫描和跨引擎验收。

每阶段先用独立 HTML + 浏览器真实输入记录顺序、目标、阶段、字段、默认动作前后状态，再用 Vue 3 验证模板展开。不能只用 dispatchEvent 验收真实激活。对照 Rust 静态与 RVUI、TS/JS 各 QuickJS/V8，覆盖 1×、1.25×、2× 和窗口失焦。模板和 CSS 热更新验证不重新编译 Rust、不链接、不重启，监听不重复且过期引用失效。旧写法凡与标准同名者只断言新语义，其余负例必须诊断。未通过不列为支持。

### E2 表单数据的实现边界

当前候选按挂载顺序收集有名称的字符串控件。显式 form 关联优先于祖先关系。只读值参与提交，禁用项、未选中的复选框和单选框不参与，多个提交按钮中只收集本次激活的按钮。表单校验失败或 submit 被取消时不会触发 formdata。浏览器对照、命令和样例见 [表单专项](../tools/events/README.md#form-data)。

Rust 路由中的 FormData 按顺序保留重名条目，同步监听器可共享修改。模板使用 [Rust](../tools/events/FormData.rv) 的 `collect($event.formData)` 或 [TS](../tools/events/FormDataTS.rv) 的方法监听。当前工作线程拿到的是派发时的快照，修改不会影响其他模板监听器或默认提交。尚未覆盖动态名称、文件、网络提交及同步脚本回写，不能据此宣称完整支持 HTML 表单提交。

## 依据

- [HTML](https://html.spec.whatwg.org/multipage/) · [Popover](https://html.spec.whatwg.org/multipage/popover.html) · [拖放](https://html.spec.whatwg.org/multipage/dnd.html)
- [DOM 派发](https://dom.spec.whatwg.org/#dispatching-events) · [Pointer Events](https://www.w3.org/TR/pointerevents3/) · [UI Events](https://www.w3.org/TR/uievents/) · [Input Events](https://www.w3.org/TR/input-events-2/)
- [Vue 事件](https://vuejs.org/guide/essentials/event-handling.html) · [表单](https://vuejs.org/guide/essentials/forms.html) · [模板引用](https://vuejs.org/guide/essentials/template-refs.html)
- 仓库核查入口为 apps/cli/src/elements.rs、crates/ruvue-backend-ruvis/src/emit/live.rs、docs/guide/templates.md。需求来自 Ruvue CSS UI 的标准写法审查及 RV-Explorer 的 BrowserSurface.rv 输入、拖动和框选讨论。
