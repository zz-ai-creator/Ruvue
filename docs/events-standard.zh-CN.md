# Ruvue 元素与事件标准

本文描述元素与事件的行为约束。具体事件是否可由宿主触发、哪些字段可绑定，请核对[事件参考](reference/events.zh-CN.md)和同版本 [CLI 能力清单](reference/capabilities.json)。

参见[事件派发与组件通信](event-dispatch.zh-CN.md)和[可用接口表](reference/events.zh-CN.md)。

## 规范优先级

1. HTML 决定元素语义、属性适用范围、默认行为与激活算法。事件路径、接口、输入设备及样式分别遵循 DOM、UI Events、Pointer Events、Input Events 和 CSS。存在标准能力时，采用原名称、值域、时序及错误行为。
2. Vue 3 只提供声明、绑定、条件、循环、组件和事件处理的模板语法。模板糖展开后必须保留第一层行为。冲突时以第一层为准。
3. 没有 Web 对应物的桌面窗口、GPU、Drawing、虚拟行池、宿主诊断归独立 Rust 宿主 API。不能把它们伪装成 HTML 事件或作为使用标准功能的前置条件。Ruvis 内部名称不受模板命名约束。

方法引用和显式调用遵循各自的传参规则，不按参数数量切换语义。标准本身规定的别名仍按标准支持。未实现的标准行为必须诊断。禁止通过组件库、样本、样式或伪造角色补偿。

## 标准事件集

每个名称均指原生事件类型，模板写作 `@类型` 或 `v-on:类型`。接口派生字段按各自规范，表中只列验收重点。

| 事件族及完整名称 | 接口与约束 |
|---|---|
| click、auxclick、dblclick、contextmenu | click 支持键盘和辅助技术激活。dblclick 按原生双击顺序，不能吞掉第二次 click。右键菜单也可来自键盘 |
| pointerdown、pointermove、pointerup、pointercancel、pointerover、pointerout、pointerenter、pointerleave、gotpointercapture、lostpointercapture | PointerEvent，区分指针身份、主指针、捕获和命中。enter/leave 不冒泡 |
| mousedown、mousemove、mouseup、mouseover、mouseout、mouseenter、mouseleave、wheel | MouseEvent / WheelEvent。兼容鼠标事件按 Pointer Events 规则派发，禁止每个指针事件机械复制。wheel 保留 deltaMode |
| keydown、keyup | KeyboardEvent，key、code、location、repeat、isComposing、修饰键。保留系统保留键边界 |
| focus、blur、focusin、focusout | FocusEvent，relatedTarget 可空。前两者不冒泡，后两者冒泡 |
| scroll、scrollend | 元素滚动位置实际改变后通知，元素 scroll 不冒泡。滚轮、键盘、拖动滑块及程序滚动均覆盖。没有位移不发 scrollend |
| beforeinput、input、change | 文本编辑按 InputEvent，非文本 input 可为 Event，change 是提交语义。按输入类型决定能否取消 |
| compositionstart、compositionupdate、compositionend | CompositionEvent。按 [UI Events](https://w3c.github.io/uievents/#events-compositionevents) 仅 start 可取消。取消预编辑时，update、beforeinput、end 的 data 为空串，未插入字符的 input.data 为 null。禁止把按键直接等同文字输入 |
| select、selectionchange、copy、cut、paste | 区分控件与文档选区、ClipboardEvent 数据及平台权限 |
| submit、reset、invalid、formdata | SubmitEvent.submitter、表单归属、约束验证、默认操作。invalid 不冒泡。没有真实表单数据构造阶段时不宣称支持 formdata |
| beforetoggle、toggle、cancel、close | ToggleEvent 用于 popover、dialog 和 details 的适用步骤。details 仅 toggle。dialog 的关闭请求可触发 cancel，close 在关闭后通知 |
| dragstart、drag、dragenter、dragover、dragleave、drop、dragend | DragEvent + DataTransfer。按源和目标分别派发，遵守数据访问阶段和 dropEffect。阻止 dragstart 则不发 dragend。启动后 Esc 取消发 dragend，dropEffect 为 none，不发 drop |
| selectstart | 主指针开始文档文本选择前派发，可取消 |
| touchstart、touchmove、touchend、touchcancel | 每个触点保留起始目标。结束和取消的触点从活动列表移除，touchcancel 不可取消 |
| fullscreenchange、fullscreenerror | 窗口根元素按实际全屏切换和进入失败派发，冒泡且不可取消 |
| load、error、abort、resize | 只对规范定义的目标开放。图片加载与窗口 resize 分开。普通元素尺寸变化走 ResizeObserver。窗口 resize 是普通 Event，无 detail，不冒泡且不可取消 |
| transitionrun、transitionstart、transitionend、transitioncancel、animationstart、animationiteration、animationend、animationcancel | 按属性或动画实例报告名称、elapsedTime 和 pseudoElement。中断不能补发成功结束 |

上述 75 个标准事件与 Chromium 搜索框扩展 `search` 共同构成当前 76 项事件清单。清单中的事件名、字段类型、浏览器派发标志和宿主默认动作须分别验收。仅有字段投影不能证明原生交互已经实现。

范围外能力另行提案，包括媒体、页面导航、pointerrawupdate 和浏览器文档生命周期。不得用宿主窗口关闭代替页面卸载。不新增过时的 keypress、mousewheel 或 DOM 变更事件。

## E12 实际派发核验

[跨引擎派发检查](../tools/events/README.md#listener-delivery)从实测 CLI 与 TypeScript 的交集生成监听器。普通场景由 48 步宿主操作覆盖 73 项，包括全屏请求被拒绝时的 `fullscreenerror`。另 4 步由图片传输实现主动取消和窗口状态回报覆盖 `abort`、`fullscreenchange`。进入、重复进入、退出只应收到两次全屏变化。两组均以监听器实际读出的类型为依据，不通过主动调用 `dispatchEvent` 计数。

Rust、QuickJS 和 V8 各自核对事件集合，两个脚本引擎分别运行 JavaScript 和 TypeScript。每次生成的 `delivery.json` 关联事件名、宿主、步骤、原始结果摘要和依赖版本。单独运行默认共十组 260 步。桌面验收使用 `--extended`，包含静态 Rust 和独立脚本宿主，共 16 组 504 步。涉及原生子组件的宿主回调组由 Rust 视图加载脚本父组件。同一个版本和配置可加 `--verify-only` 复核已保存的场景、轨迹、宿主及锁文件，缺失或不一致即报错。结果只证明从指定输入到监听器的路径可达，真实设备、系统窗口切换、全部字段和默认动作仍需按各自条件验证。

## HTMLElementEventMap 未实现项

以 TypeScript 5.9.3 的 `HTMLElementEventMap` 为基准，107 个名称中已注册 75 个（70.09%）。另有 `search` 扩展，不计入分子。以下 32 个名称均保留在原始缺口清单中。分类只用于决定后续工作，不代表已实现或已通过行为验证。

### 保留待条件具备后评估（27 项）

| 事件 | 数量 | 重开条件 |
|---|---:|---|
| `canplay`、`canplaythrough`、`cuechange`、`durationchange`、`emptied`、`ended`、`loadeddata`、`loadedmetadata`、`loadstart`、`pause`、`play`、`playing`、`progress`、`ratechange`、`seeked`、`seeking`、`stalled`、`suspend`、`timeupdate`、`volumechange`、`waiting` | 21 | 宿主提供音视频资源选择、缓冲、播放、定位和字幕轨状态。图片传输不能代替媒体加载流程。 |
| `contextlost`、`contextrestored` | 2 | Canvas 能识别具体上下文丢失、取消恢复及实际恢复。普通重绘和尺寸变化不触发。 |
| `pointerrawupdate` | 1 | 输入后端能提供原始高频样本，且能验证与合并事件、`pointermove` 的顺序。 |
| `beforematch` | 1 | 支持 `hidden="until-found"` 和查找或片段导航引发的内容显现。 |
| `slotchange` | 1 | 提供 Shadow DOM 插槽分配及其变更通知。Vue 插槽重渲染不等同于节点重新分配。 |
| `securitypolicyviolation` | 1 | 实际执行内容安全策略（CSP），能给出违规指令、受阻资源和报告信息。 |

### 明确不实现（5 项）

| 事件 | 数量 | 处理方式 |
|---|---:|---|
| `keypress` | 1 | 已废弃。按键使用 `keydown`、`keyup`，文字编辑使用 `beforeinput`、`input` 和组合事件。 |
| `webkitanimationstart`、`webkitanimationiteration`、`webkitanimationend`、`webkittransitionend` | 4 | 仅使用 `animationstart`、`animationiteration`、`animationend`、`transitionend`，不提供前缀别名或重复派发。 |

[分类清单](../tools/events/html-event-policy.json)与[名称核对命令](../tools/events/README.md#event-name-inventory)用于增量复核。新增未分类缺口单独报错，已补齐项和参考表移除项分别列出。原有行为测试与阈值保持独立。

## 派发和对象契约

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

## 常用绑定

- 元素方法引用 `@input="edit"` 接收事件。只需要文本时使用 `@input="edit($event.target.value)"`。复选框的勾选状态读取 `checked`。
- 右键菜单使用 `@contextmenu.prevent="menu(item.id, $event.clientX, $event.clientY)"`，坐标相对视口。
- 滚动变化使用 `scroll`，尺寸和相交状态见[布局观察](layout-events.md)。观察器无法提供虚拟列表的精确挂载行数。
- 桌面命令和图形拾取使用[宿主 API](guide/script-host.zh-CN.md)。

## 事件实现与验证

以[事件参考](reference/events.zh-CN.md)查询宿主支持范围、默认行为和传参规则。无参 Rust 动作显式调用，例如 @click="increment()"。捕获、目标、冒泡和默认操作按同一逻辑树验证。

先用独立 HTML + 浏览器真实输入记录顺序、目标、阶段、字段、默认动作前后状态，再用 Vue 3 验证模板展开。不能只用 dispatchEvent 验收真实激活。对照 Rust 静态与 RVUI、TS/JS 各 QuickJS/V8，覆盖 1×、1.25×、2× 和窗口失焦。模板和 CSS 热更新验证不重新编译 Rust、不链接、不重启，监听不重复且过期引用失效。旧写法凡与标准同名者只断言新语义，其余负例必须诊断。未通过不列为支持。

### 在模板监听器里读取同步派发结果

在可变的实时 Rust 监听器中，用已知来源的元素和一个自定义事件描述进行派发。
[SyncDispatch](../tools/events/SyncDispatch.rv) 从当前文档查找目标。
[SyncImplicit](../tools/events/SyncImplicit.rv) 从当前事件取得目标，无需声明 Tasks。

```rust
let init = EventInit { bubbles: true, cancelable: true, composed: false };
let request = CustomEvent::new("notify", "block".to_owned(), init);
let accepted = port.dispatch_event(request);
assert_eq!(accepted, Ok(false)); // 该例的监听器阻止了默认动作
```

这是模板编译器识别的表达式。目标和参数按源顺序各求值一次。编译器在调用点交还
State 和 Tasks，内层监听结束后再恢复原方法。下一行能读取内层对同一实例所做的修改。
`Ok(false)` 表示可取消的事件已被取消，`Ok(true)` 包括不可取消事件。
已卸载目标返回 `Err(WebError::Disconnected)`。若发送组件已卸载，不能在新实例上继续原方法。

转换要求单参数方法调用、已识别的 DOM 元素来源和可恢复的监听器入口。
普通库代码不能直接调用这个模板表达式。宏参数、闭包和未知来源均不可假定经过转换。
先将结果赋给局部变量，再写断言。原三参数调用没有别名，迁移时需明确设置冒泡和取消选项。

### 需要在外层方法结束后执行的请求

[ResumeDispatch](../tools/events/ResumeDispatch.rv) 使用
`tasks.dispatch_event(&element, name, detail, init, |state, accepted| { ... })`。
方法本身返回请求登记结果。要依赖派发后的状态或取消判断，请把后续语句放入回调。
原方法交还状态后，宿主在同一个外层事件中逐条执行请求和回调。每条请求经过现有
Rust 路由，回调取得新的可变状态借用。回调收到 `Ok(false)` 表示事件被有效取消，`Ok(true)` 表示未取消。
引用已卸载的实例时返回 `Err(WebError::Disconnected)`，即使同 ID 的元素已重新挂载，
也不会向它发送旧请求。

[NestedDispatch](../tools/events/NestedDispatch.rv) 验证两层派发的执行顺序 `STPRBE`。
内层 probe 被取消，外层 notify 恢复后继续冒泡，最后回到 click。
[浏览器对照](../tools/events/target_browser.py) 还单独检查移除后的原节点。
浏览器持有的 Node 在脱离文档后仍能运行自身监听器，Rust 已卸载的组件引用无法保留该节点。
两端都不能将原事件转发给同 ID 的新节点。

验证顺序为 `S1BN2Y`。发送方记录 S，第一条目标监听写入 1 并取消，父监听看到取消并写入 B，
恢复后写入 N。第二条关闭冒泡且不可取消，目标写入 2，恢复后写入 Y。重复操作不增加注册。
工作线程仅在明确暂停时接收内层监听帧，普通查询期间依旧拒绝重入。
续调按组件挂载实例校验，不将回调交给同键的新实例。当前实验限制嵌套深度为 16，
每个监听帧至多处理 MAX_EVENTS 条续调。使用 Tasks 登记的请求，其派发结果只在各自的续调里可读。

### Rust 可变监听器的派发边界

DOM 的同步派发契约要求调用返回前完成监听器和取消判断。当前 Rust 宿主在持有组件的可变借用时仍有以下限制。

- 需要立即读取取消结果时，使用上面的单参数模板表达式。需要先完成外层方法时，使用
  `tasks.dispatch_event(&node, name, detail, init, |state, result| { ... })`。
  同一次监听登记的多条 Tasks 请求在进入内层监听前整批取出，避免内层误领外层的后续请求。
- 宿主释放本次组件可变借用后才依次处理嵌套请求。`tools/events/CustomPort.rv` 的发送方先写入 S 和 E，再出现接收方的 1、B1、2、3、B3。第二次发送关闭冒泡。这个用例验证顺序、目标和无重入，不计为同步派发达标。
- `WebElement::click()` 返回 `()`。Rust 活监听器提交的点击与自定义事件共用本次派发的队列。
  [ClickOrder](../tools/events/ClickOrder.rv) 与 [Chrome 对照](../tools/events/target_browser.py) 验证交错提交的顺序。
  取消首次点击时复选框恢复原值，下一条自定义事件读取未选中。第二次点击依次触发 input、change，
  然后下一条自定义事件读取已选中。点击监听中对同一元素的递归点击无效，焦点保持不变。
  [DirectClick](../tools/events/DirectClick.rv) 验证 Rust 模板监听器连续两次直接调用的顺序。
  编译器对接收可变 State 和实时事件的方法识别嵌套激活。可用 [TargetClick](../tools/events/TargetClick.rv) 中的
  `event.target().as_element()` 获取元素，无需显式声明 Tasks。声明 Tasks 后还可按
  [ActiveClick](../tools/events/ActiveClick.rv) 使用 `tasks.host().document().active_element()`。
  在方法外层及受支持的条件分支中也可使用
  `let node = tasks.host().document().get_element_by_id("box").unwrap();` 后的
  `node.click();`。查询也可使用 `query_selector("#box").unwrap().unwrap()`，分别取出 Result 和 Option。
  [HandleClick](../tools/events/HandleClick.rv) 复用局部 Document，先用 let Some 和克隆句柄触发一次被取消的点击，
  再遍历 query_selector_all 返回的元素。两次点击各自在下一条语句前完成。元素上的 closest 和 query_selector 同样支持解包。
  [BranchClick](../tools/events/BranchClick.rv) 验证 if、else 以及通过 ID 取得元素的 if let Some 分支。
  取消第一次点击后先在分支内读回半选状态，末尾条件为假仍继续执行外层语句，第二次点击后读取已选中。
  局部自有值可跨点击保留，
  每次重新借用同一挂载实例的 State 和 Tasks。借用局部变量跨越点击会受到 Rust 生命周期检查。
  [MatchClick](../tools/events/MatchClick.rv) 另验 match 分支、守卫、模式绑定和单表达式点击。
  [EmitClick](../tools/events/EmitClick.rv) 覆盖返回 Emit 与 Vec<Emit> 的可变监听器。
  嵌套点击结束前暂不返回组件事件。恢复后由同一个组件路由按返回顺序处理，转发保留原事件的取消状态。
  [LoopClick](../tools/events/LoopClick.rv) 对照浏览器，覆盖 for、while、loop 中的 continue、break、取消回滚和局部变量。
  编译器让 Rust 状态机保留控制流。每次暂停都把 State 和 Tasks 交还原实例，由原派发内核执行激活。
  恢复前核对挂载身份，卸载或同键重挂不会把旧监听器接到新实例。
  [参数快照](../tools/events/ContextClickChild.rv) 在进入监听器时复制签名中声明的 Props、Inject、Models 和 Refs 字段。
  点击后的节点状态通过实时 WebElement 读取。组件引用仍保留本次调用入口的快照。
  CLI 通过 `eventContract.standardListener.rust.nestedClick` 列出适用条件和未识别调用的处理方式。
  [HelperClick](../tools/events/HelperClick.rv) 将已识别的元素传给 State 固有方法的 `&WebElement` 参数。
  该方法调用 `node.click()` 后立即读取 `self.selected`。第一次取消后读到 false，第二次提交后读到 true。
  [TaskHelper](../tools/events/TaskHelper.rv) 还覆盖辅助方法之间传递同一 `&mut Tasks<Self>` 的情形。
  [CurrentClick](../tools/events/CurrentClick.rv) 从 `current_target()` 取得当前监听目标，
  再沿相邻元素或父元素的子集合找到同一控件。每次点击结束后可立即读取取消或提交结果。
  `current_target()` 和 `related_target()` 可能为空，须先取出目标，再在监听期间调用 `as_element()`。
  编译器只对能跟踪来源的调用分段。未识别的调用在交还当前借用后才执行，后续语句可能先读到旧状态。
  若依赖激活后的状态，使用 `tasks.click(&node, move |state, result| { ... })`。
  续调发生在本次外层监听内，保留原事件的目标、当前目标及阶段。
  在 click 监听中读取 `checked()` 和 `indeterminate()` 可见预激活状态。
  点击被取消时，续调读取回滚后的值。单选按钮取消时以此时两个节点的组归属为准。
  [HTML 取消激活步骤](https://html.spec.whatwg.org/multipage/input.html#the-input-element)
  要求原选项仍与目标同组才能恢复它。Chrome 159 在仅目标换组时保留了目标的选中状态，
  此分歧单独记录，不能用其覆盖标准断言。
- `tools/events/LiveSnapshot.rv` 读取的是最后一次宿主公告。同帧两次发送后序号增加二，读取只得到后一条。该记录不能证明辅助技术已逐条朗读。

### 迁移子树的事件验收

移动 Teleport 子树时，组件注入和组件事件仍归源端。DOM 捕获、冒泡和顺序焦点按当前目标端的实际祖先和子序计算。用 `tools/events/Teleport.rv` 检查禁用后回源、重新启用、切换到 body 和返回原目标时的节点身份、焦点和日志。用 `TeleportEdit.rv` 检查同目标多实例顺序、目标隐藏与恢复，以及移动前后的编辑值和选区。

### 表单数据的实现边界

表单按挂载顺序收集有名称的字符串控件。显式 form 关联优先于祖先关系。只读值参与提交，禁用项、未选中的复选框和单选框不参与，多个提交按钮中只收集本次激活的按钮。表单校验失败或 submit 被取消时不会触发 formdata。浏览器对照、命令和样例见 [表单专项](../tools/events/README.md#form-data)。

Rust 路由中的 FormData 按顺序保留重名条目。模板使用 [Rust](../tools/events/FormData.rv) 的 `collect($event.formData)` 或 [TS](../tools/events/FormDataTS.rv) 的方法监听。同步派发期间，[JS](../tools/events/FormMutateJS.rv) 和 [TS](../tools/events/FormMutateTS.rv) 监听器可用 `append`、`set` 和 `delete` 修改字符串条目。同一次派发的后续监听器能读到修改，下一次提交重新收集控件值。回调结束后保留的脚本对象不能继续写回。尚未覆盖动态名称、文件和网络提交。

## 依据

- [HTML](https://html.spec.whatwg.org/multipage/) · [Popover](https://html.spec.whatwg.org/multipage/popover.html) · [拖放](https://html.spec.whatwg.org/multipage/dnd.html)
- [DOM 派发](https://dom.spec.whatwg.org/#dispatching-events) · [Pointer Events](https://www.w3.org/TR/pointerevents3/) · [UI Events](https://www.w3.org/TR/uievents/) · [Input Events](https://www.w3.org/TR/input-events-2/)
- [Vue 事件](https://vuejs.org/guide/essentials/event-handling.html) · [表单](https://vuejs.org/guide/essentials/forms.html) · [模板引用](https://vuejs.org/guide/essentials/template-refs.html)
- 仓库核查入口为 apps/cli/src/elements.rs、crates/ruvue-backend-ruvis/src/emit/live.rs、docs/guide/templates.md。需求来自 Ruvue CSS UI 的标准写法审查及 RV-Explorer 的 BrowserSurface.rv 输入、拖动和框选讨论。
