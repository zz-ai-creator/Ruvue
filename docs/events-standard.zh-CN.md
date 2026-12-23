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
| compositionstart、compositionupdate、compositionend | CompositionEvent。保留组合态、候选提交和取消，禁止把按键直接等同文字输入 |
| select、selectionchange、copy、cut、paste | 区分控件与文档选区、ClipboardEvent 数据及平台权限 |
| submit、reset、invalid、formdata | SubmitEvent.submitter、表单归属、约束验证、默认操作。invalid 不冒泡。没有真实表单数据构造阶段时不宣称支持 formdata |
| beforetoggle、toggle、cancel、close | ToggleEvent 用于 popover、dialog 和 details 的适用步骤。details 仅 toggle。dialog 的关闭请求可触发 cancel，close 在关闭后通知 |
| dragstart、drag、dragenter、dragover、dragleave、drop、dragend | DragEvent + DataTransfer。按源和目标分别派发，遵守数据访问阶段和 dropEffect。阻止 dragstart 则不发 dragend。启动后 Esc 取消发 dragend，dropEffect 为 none，不发 drop |
| load、error、abort、resize | 只对规范定义的目标开放。图片加载与窗口 resize 分开。普通元素尺寸变化走 ResizeObserver。窗口 resize 是普通 Event，无 detail，不冒泡且不可取消 |
| transitionrun、transitionstart、transitionend、transitioncancel、animationstart、animationiteration、animationend、animationcancel | 按属性或动画实例报告名称、elapsedTime 和 pseudoElement。中断不能补发成功结束 |

范围外能力另行提案，包括媒体、页面导航、Touch Events、pointerrawupdate 和浏览器文档生命周期。不得用宿主窗口关闭代替页面卸载。不新增过时的 keypress、mousewheel 或 DOM 变更事件。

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

### 表单数据的实现边界

表单按挂载顺序收集有名称的字符串控件。显式 form 关联优先于祖先关系。只读值参与提交，禁用项、未选中的复选框和单选框不参与，多个提交按钮中只收集本次激活的按钮。表单校验失败或 submit 被取消时不会触发 formdata。浏览器对照、命令和样例见 [表单专项](../tools/events/README.md#form-data)。

Rust 路由中的 FormData 按顺序保留重名条目。模板使用 [Rust](../tools/events/FormData.rv) 的 `collect($event.formData)` 或 [TS](../tools/events/FormDataTS.rv) 的方法监听。同步派发期间，[JS](../tools/events/FormMutateJS.rv) 和 [TS](../tools/events/FormMutateTS.rv) 监听器可用 `append`、`set` 和 `delete` 修改字符串条目。同一次派发的后续监听器能读到修改，下一次提交重新收集控件值。回调结束后保留的脚本对象不能继续写回。尚未覆盖动态名称、文件和网络提交。

## 依据

- [HTML](https://html.spec.whatwg.org/multipage/) · [Popover](https://html.spec.whatwg.org/multipage/popover.html) · [拖放](https://html.spec.whatwg.org/multipage/dnd.html)
- [DOM 派发](https://dom.spec.whatwg.org/#dispatching-events) · [Pointer Events](https://www.w3.org/TR/pointerevents3/) · [UI Events](https://www.w3.org/TR/uievents/) · [Input Events](https://www.w3.org/TR/input-events-2/)
- [Vue 事件](https://vuejs.org/guide/essentials/event-handling.html) · [表单](https://vuejs.org/guide/essentials/forms.html) · [模板引用](https://vuejs.org/guide/essentials/template-refs.html)
- 仓库核查入口为 apps/cli/src/elements.rs、crates/ruvue-backend-ruvis/src/emit/live.rs、docs/guide/templates.md。需求来自 Ruvue CSS UI 的标准写法审查及 RV-Explorer 的 BrowserSurface.rv 输入、拖动和框选讨论。
