# DOM 事件与组件通信

在 HTML 元素上，`@input="observe"` 是 `v-on:input="observe"` 的简写。方法接收事件对象。显式调用时用 `observe($event)` 传递事件，用 `save($event.target.value)` 只传值。Rust、JavaScript 和 TypeScript 遵循相同的事件名称和传播规则。

在[文本编辑示例](../../tools/events/BeforeValue.rv)中，beforeinput 发生在更改之前。用 Rust 的 `prevent_default()` 或脚本的 `preventDefault()` 取消可取消的默认动作。停止冒泡是独立操作。文本框的 input 表示实际编辑，change 表示提交。请按下表选择具体事件类型。

组件声明的事件由直接父组件接收。组件发出通知不会再次触发 DOM 冒泡。[原事件转发](../../tools/events/LiveParent.rv)保留原事件类型和取消状态。需要同步模型时使用 `v-model` 或 `v-model:checked`。

Rust [集合示例](../../tools/events/CollectionHost.rv)使用 `Vec<(String, String)>` 传入有序键值对，并以 `Vec<String>` 返回选项。可选输入区分缺省、空集合和显式值。[多层转发](../../tools/events/OptionalForward.rv)区分缺省和 false。集合参数限 Rust 组件之间使用。

候选宿主仅部分接入。projected 表示编译器可投影列出的字段，native-click 覆盖普通元素、原生控件和显式 ARIA 按钮。div 的独立焦点和键盘行为要求 element-behavior 1，controlled-value 为受控输入。checkbox-radio-editor-single-select 包括复选框、单选按钮、文本编辑器与单选下拉框。焦点和指针边界事件中，Rust 用 `$event.relatedTarget.id` 读取关联节点 ID。没有关联节点或节点无 ID 时都得到空字符串。JS/TS 方法中可用 `event.relatedTarget?.id` 区分 null 目标和空 ID。文本提交用 change 读取 target.value。对复选框与单选按钮，click、input 和 change 的 choiceFields 提供 target.checked、target.indeterminate 和 [target.value](../../tools/events/ChoiceValue.rv)。未指定 value 时提交值为 on，取消选中不改变该值。abort 仅投递至仍订阅已中止加载的图片。普通元素 popover 的 beforetoggle 仅在打开时可取消，状态切换后排队发送 toggle。details 只发送 toggle。模态对话框的 cancel 与 close 需要 popup-events 1，formdata 模板回调读取有序字符串快照，unverified 尚未确认。原生路由要求 Ruvis 的 raw-input、activation-preview、edit-preview、motion-events 均为版本 1，注册表 0.2.6 已提供。Conditional 取决于来源。

主指针在可选文本上开始新选区前派发可取消的 selectstart。触摸事件的 touches、targetTouches 和 changedTouches 按起始目标跟踪，取消或结束的触点只出现在 changedTouches 中。触点坐标相对于宿主视图，宿主没有独立的屏幕原点。见[触摸](../../tools/events/TouchTS.rv)。

窗口根元素在原生全屏状态实际改变时派发 fullscreenchange，进入全屏请求被拒绝时派发 fullscreenerror。两者冒泡且不可取消。document.fullscreenElement 在全屏时指向窗口根元素，其他情况下为 null。仅支持整个窗口，未实现任意子元素全屏。

图片传输成功派发 load，失败派发 error。加载器主动中止当前请求时只派发 abort。换源或卸载会丢弃过期结果，不会合成 abort。window-size 仅用于窗口。css-motion 表示元素的 CSS 动画和过渡，生成的 ::before 和 ::after 以所属元素为事件目标。延迟动画取消时的浏览器差异见[时序对照](../../tools/events/README.md#generated-boxes)。

标准监听器在同步派发时可读取 `type`, `target.id`, `currentTarget.id`, `eventPhase`, `timeStamp`, `bubbles`, `cancelable`, `defaultPrevented`, `isTrusted`, `composed`, `composedPath()`。
模板中可独立同步调用 `$event.preventDefault()`, `$event.stopPropagation()`, `$event.stopImmediatePropagation()`。
当前 isTrusted 为 false。composed 是事件标志。Chrome 的 submit 差异见[实测记录](../../tools/events/README.md#composed-flag)。

Rust 方法引用 `@click="record"` 同步调用 `fn record(&mut self, e: Event)`。可用 `record($event)` 混合传入标量。监听期间通过 `e.target()`、`e.current_target()` 和 `e.composed_path()` 读取路径，通过 `e.prevent_default()` 取消可取消的非被动事件。参见 [Rust 示例](../../tools/events/Snapshot.rv) 和 [组件透传](../../tools/events/LiveParent.rv)。

在 Rust 活动监听器中，[CurrentClick](../../tools/events/CurrentClick.rv) 通过当前目标的同级元素与父元素的子集合找到同一控件。[LookupClick](../../tools/events/LookupClick.rv) 使用 `and_then` 的单参数方法调用及字面量下标取得元素引用。点击结束后即可读取取消或提交的结果。编译器无法跟踪元素来源时，使用 `tasks.click` 的回调读取结果。详见[同步边界](../architecture/events-review.zh-CN.md#同步边界)。

组件可同步转发活动事件。[受控组件](../../tools/events/ControlledField.rv) 使用 `Emit::Change(event, value)`，父级获取原事件和单独的值，组件通知不向祖先冒泡。JS/TS 的同一次 DOM 派发在各阶段保留事件身份，返回后不再提供活动路径。

脚本主动派发支持元素、`document`、`document.defaultView`、媒体查询列表和取消信号。元素的捕获路径由窗口经文档到达目标，冒泡按相反方向返回。`load` 的路径止于文档。媒体查询列表和取消信号只在目标上派发。手动派发 `abort` 不改变 `signal.aborted`，要取消操作请调用 `controller.abort()`。示例见[脚本派发](../../tools/events/DispatchTS.rv)和[文档与窗口](../../tools/events/LocalTargetsTS.rv)。这些示例覆盖同一组件作用域内的主动派发，未验证跨组件的全局平台监听。

脚本端 `addEventListener` 和 `removeEventListener` 返回 `undefined`。`dispatchEvent` 在事件被取消时返回 false。方法监听支持有序字符串表单、纯文本剪贴板和受保护的拖放数据。自定义复制或剪切须取消默认动作。仅 dragstart 可改载荷，仅 dragstart 和 drop 可读字符串，不传原生文件路径。见[数据用例](../../tools/events/LiveStores.rv)与[拖放用例](../../tools/events/LiveDrag.rv)。脚本的 `WebElement.addEventListener` 同步参与派发，非被动监听器可以取消可取消事件。Rust 的 `Subscription::drain` 只读取事后通知。

[编辑前事件](../../tools/events/BeforeValue.rv) 的 `target.value` 是本次修改前的已提交文本，`input` 读取修改后文本。密码框不传原文。阻止可取消的 `beforeinput` 后不会产生对应的 `input`。[父容器委托](../../tools/events/EditorParent.rv) 可从 `@input.capture`、`@input` 和 `@change` 读取后代控件的 `target.value`。复选框的 value 是提交值，勾选状态另看 checked。下拉框和复选框触发普通 Event，Rust 委托监听中缺少的 inputType 和 data 投影为空字符串，isComposing 为 false。普通文本框使用 `v-model` 或 [受控 `:value`](../../tools/events/Controlled.rv) 配合 `@input` 时，可读取 `target.value`、`inputType`、`isComposing`、`data`。删除时 `data` 在 Rust 字符串投影中为空，在 JS/TS 中为 null。受控输入由处理函数决定是否写回，处理函数拒绝后恢复原值，失焦不提交被拒绝的修改。[一次性监听](../../tools/events/ControlledOnce.rv) 消耗后，后续输入保留在编辑器中，失焦仍可提交 change。普通模型在目标捕获监听后、普通输入监听前更新，`.lazy` 等到 change。参见 [Rust](../../tools/events/ModelInput.rv) 和 [TS](../../tools/events/ModelInputTS.rv)。[捕获阶段触发界面刷新](../../tools/events/README.md#text-input-and-model-listeners) 仍有时序差异。

| Name | Interface | Target | Bubbles | Cancelable | Composed | Requires | Candidate | Projected fields |
|---|---|---|---|---|---|---|---|---|
| click | PointerEvent | element | Yes | Yes | True | native-input | native-click | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| auxclick | PointerEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| contextmenu | PointerEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerdown | PointerEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointermove | PointerEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerup | PointerEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerover | PointerEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerout | PointerEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointercancel | PointerEvent | element | Yes | No | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| gotpointercapture | PointerEvent | element | Yes | No | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| lostpointercapture | PointerEvent | element | Yes | No | True | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerenter | PointerEvent | element | No | No | False | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| pointerleave | PointerEvent | element | No | No | False | native-input | projected | clientX, clientY, pointerId, button, buttons, shiftKey, ctrlKey, altKey, metaKey, pointerType, isPrimary, pressure, detail, relatedTarget.id, movementX, movementY, x, y |
| dblclick | MouseEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mousedown | MouseEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mouseup | MouseEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mousemove | MouseEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mouseover | MouseEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mouseout | MouseEvent | element | Yes | Yes | True | native-input | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mouseenter | MouseEvent | element | No | No | False | native-input | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| mouseleave | MouseEvent | element | No | No | False | native-input | projected | clientX, clientY, button, buttons, shiftKey, ctrlKey, altKey, metaKey, detail, relatedTarget.id, movementX, movementY, x, y |
| wheel | WheelEvent | element | Yes | Conditional | True | native-input | projected | clientX, clientY, deltaX, deltaY, deltaMode, deltaZ, shiftKey, ctrlKey, altKey, metaKey, x, y |
| keydown | KeyboardEvent | focus | Yes | Yes | True | native-input | projected | key, code, repeat, isComposing, shiftKey, ctrlKey, altKey, metaKey, location |
| keyup | KeyboardEvent | focus | Yes | Yes | True | native-input | projected | key, code, repeat, isComposing, shiftKey, ctrlKey, altKey, metaKey, location |
| focus | FocusEvent | focus | No | No | True | native-input | projected | relatedTarget.id |
| blur | FocusEvent | focus | No | No | True | native-input | projected | relatedTarget.id |
| focusin | FocusEvent | focus | Yes | No | True | native-input | projected | relatedTarget.id |
| focusout | FocusEvent | focus | Yes | No | True | native-input | projected | relatedTarget.id |
| scroll | Event | scroll | No | No | False | native-input | projected | target.scrollLeft, target.scrollTop, target.id, currentTarget.scrollLeft, currentTarget.scrollTop, currentTarget.id |
| scrollend | Event | scroll | No | No | False | native-input | projected | target.scrollLeft, target.scrollTop, target.id, currentTarget.scrollLeft, currentTarget.scrollTop, currentTarget.id |
| beforeinput | InputEvent | editing | Yes | Conditional | True | editing-form | projected | target.value, inputType, isComposing, data |
| input | InputEvent or Event | editing | Yes | No | True | editing-form | controlled-value | target.value |
| change | Event | control | Yes | No | False | editing-form | checkbox-radio-editor-single-select | target.value |
| select | Event | control | Yes | No | False | editing-form | editor-commands; selection-events=1 for pointer and document |  |
| selectionchange | Event | selection | Conditional | No | False | editing-form | editor-commands; selection-events=1 for pointer and document |  |
| compositionstart | CompositionEvent | editing | Yes | Yes | True | editing-form | projected | data |
| compositionupdate | CompositionEvent | editing | Yes | No | True | editing-form | projected | data |
| compositionend | CompositionEvent | editing | Yes | No | True | editing-form | projected | data |
| copy | ClipboardEvent | editing | Yes | Yes | True | editing-form | clipboard-preview=1 |  |
| cut | ClipboardEvent | editing | Yes | Yes | True | editing-form | clipboard-preview=1 |  |
| paste | ClipboardEvent | editing | Yes | Yes | True | editing-form | clipboard-preview=1 |  |
| submit | SubmitEvent | form | Yes | Yes | False | editing-form | projected | submitter.id |
| reset | Event | form | Yes | Yes | False | editing-form | projected |  |
| invalid | Event | control | No | Yes | False | editing-form | projected | target.id |
| formdata | FormDataEvent | form | Yes | No | False | editing-form | ordered-mutable-strings | formData |
| beforetoggle | ToggleEvent | overlay | No | Conditional | False | activation | html-popover | oldState, newState, source.id |
| toggle | ToggleEvent | disclosure | No | No | False | activation | details-anchored-popup-and-html-popover | oldState, newState, source.id |
| cancel | Event | dialog | No | Conditional | False | activation | dialog popup-events=1 |  |
| close | Event | dialog | No | No | False | activation | dialog popup-events=1 |  |
| dragstart | DragEvent | drag-source | Yes | Yes | True | activation | drag-events=1 | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| drag | DragEvent | drag-source | Yes | Yes | True | activation | drag-events=1 | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| dragend | DragEvent | drag-source | Yes | No | True | activation | drag-events=1 | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| dragenter | DragEvent | drop-target | Yes | Yes | True | activation | projected | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| dragover | DragEvent | drop-target | Yes | Yes | True | activation | projected | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| drop | DragEvent | drop-target | Yes | Yes | True | activation | projected | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| dragleave | DragEvent | drop-target | Yes | No | True | activation | projected | clientX, clientY, dataTransfer, dataTransfer.effectAllowed, dataTransfer.dropEffect, shiftKey, ctrlKey, altKey, metaKey, button, buttons, detail, x, y |
| load | Event | resource | No | No | False | render-resource | img-request | target.id |
| error | Event | resource | No | No | False | render-resource | img-request | target.id |
| abort | Event | resource | No | No | False | render-resource | img-request-cancellation | target.id |
| resize | Event | window | No | No | False | render-resource | window-size |  |
| transitionrun | TransitionEvent | element | Yes | No | False | render-resource | css-motion | propertyName, elapsedTime, pseudoElement |
| transitionstart | TransitionEvent | element | Yes | No | False | render-resource | css-motion | propertyName, elapsedTime, pseudoElement |
| transitionend | TransitionEvent | element | Yes | No | False | render-resource | css-motion | propertyName, elapsedTime, pseudoElement |
| transitioncancel | TransitionEvent | element | Yes | No | False | render-resource | css-motion | propertyName, elapsedTime, pseudoElement |
| animationstart | AnimationEvent | element | Yes | No | False | render-resource | css-motion | animationName, elapsedTime, pseudoElement |
| animationiteration | AnimationEvent | element | Yes | No | False | render-resource | css-motion | animationName, elapsedTime, pseudoElement |
| animationend | AnimationEvent | element | Yes | No | False | render-resource | css-motion | animationName, elapsedTime, pseudoElement |
| animationcancel | AnimationEvent | element | Yes | No | False | render-resource | css-motion | animationName, elapsedTime, pseudoElement |
| search | Event | editing | Yes | No | False | editing-form | search-box=1; search-clear=1 for Escape | target.value |
| selectstart | Event | selection | Yes | Yes | False | editing-form | selectable-text-preview |  |
| touchstart | TouchEvent | element | Yes | Conditional | True | native-input | touch-contacts | shiftKey, ctrlKey, altKey, metaKey, touches.length, targetTouches.length, changedTouches.length |
| touchmove | TouchEvent | element | Yes | Conditional | True | native-input | touch-contacts | shiftKey, ctrlKey, altKey, metaKey, touches.length, targetTouches.length, changedTouches.length |
| touchend | TouchEvent | element | Yes | Yes | True | native-input | touch-contacts | shiftKey, ctrlKey, altKey, metaKey, touches.length, targetTouches.length, changedTouches.length |
| touchcancel | TouchEvent | element | Yes | No | True | native-input | touch-contacts | shiftKey, ctrlKey, altKey, metaKey, touches.length, targetTouches.length, changedTouches.length |
| fullscreenchange | Event | window | Yes | No | True | render-resource | window-fullscreen |  |
| fullscreenerror | Event | window | Yes | No | True | render-resource | window-fullscreen |  |

## 事件字段类型与单位

下表描述接口契约。模板可读字段见上表 Projected fields。deltaMode 为 0、1、2 时分别按 CSS 像素、行、页计算。

| Field | Type | Unit |
|---|---|---|
| CompositionEvent.data | string | — |
| altKey | boolean | — |
| animationName | string | — |
| bubbles | boolean | — |
| button | number | — |
| buttons | number | — |
| cancelable | boolean | — |
| changedTouches | TouchList | — |
| clientX | number | CSS px |
| clientY | number | CSS px |
| clipboardData | DataTransfer or null | — |
| code | string | — |
| composed | boolean | — |
| ctrlKey | boolean | — |
| currentTarget | EventTarget or null | — |
| data | string or null | — |
| dataTransfer | DataTransfer or null | — |
| defaultPrevented | boolean | — |
| deltaMode | number | — |
| deltaX | number | deltaMode |
| deltaY | number | deltaMode |
| deltaZ | number | deltaMode |
| detail | number | — |
| elapsedTime | number | s |
| eventPhase | number | — |
| formData | FormData | — |
| height | number | CSS px |
| inputType | string | — |
| isComposing | boolean | — |
| isPrimary | boolean | — |
| isTrusted | boolean | — |
| key | string | — |
| location | number | — |
| metaKey | boolean | — |
| movementX | number | CSS px |
| movementY | number | CSS px |
| newState | string | — |
| offsetX | number | CSS px |
| offsetY | number | CSS px |
| oldState | string | — |
| pageX | number | CSS px |
| pageY | number | CSS px |
| pointerId | number | — |
| pointerType | string | — |
| pressure | number | — |
| propertyName | string | — |
| pseudoElement | string | — |
| relatedTarget | EventTarget or null | — |
| repeat | boolean | — |
| screenX | number | CSS px |
| screenY | number | CSS px |
| shiftKey | boolean | — |
| source | Element or null | — |
| submitter | HTMLElement or null | — |
| target | EventTarget or null | — |
| targetTouches | TouchList | — |
| timeStamp | number | ms |
| touches | TouchList | — |
| type | string | — |
| width | number | CSS px |
| x | number | CSS px |
| y | number | CSS px |
