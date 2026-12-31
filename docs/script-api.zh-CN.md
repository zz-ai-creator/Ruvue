# Web API 与原生扩展

[English](script-api.md) · [文档](README.zh-CN.md) · [宿主操作示例](guide/script-host.zh-CN.md)

使用 `ruvue api --json` 或 `ruvue api querySelector --json` 查看能力级别。对照 [CLI 清单](reference/capabilities.json) 和 [TypeScript 声明](../types/ruvue.d.ts) 核对可用成员。纯 Rust 无需 VM。JS 和 TS 的 setup 可直接使用 `document`、`window`、`EventTarget`、几何构造器及计时器。显式导入的宿主接口使用同一作用域。

用 `ruvue api Element.getBoundingClientRect --json` 查看 `contracts` 中的单项契约。用 `Document.querySelector` 或 `Element.querySelector` 区分查询范围。请核对 `contractVersion`、`contractLevels` 和独立的 `unsupported` 清单。下例在 Rust 回调或 TypeScript setup 中读取最近一次已提交的布局。

<!-- mounted-example -->
```rust
fn measured_width(element: &WebElement) -> Option<f64> {
    element.get_bounding_client_rect().map(|rect| rect.width)
}
```

```ts
import type { WebElement } from "ruvue/host"
function measuredWidth(element: WebElement): number | undefined {
  return element.getBoundingClientRect()?.width
}
```
<!-- mounted-example -->

通过 `ruvue capabilities --json` 中的 `scriptHost.webGlobals` 查询支持的名称。TypeScript 浏览器类型库覆盖的范围更广，需要精确类型时可使用 `import type { WebGlobals } from "ruvue/host"`。组件内的裸名称与作用域内的 `globalThis` 共享本组件的监听器和计时器。满足 `self === window` 和 `window === document.defaultView`。VM 全局对象和窗口对象各自独立。原生操作继续通过模块导入。

`Event.srcElement` 跟随 `target`。`returnValue = false` 与 `preventDefault()` 遵循同一取消规则。派发期间忽略 `initEvent()` 重置。m11 至 m44 只读展示二维变换的 4×4 表示。Canvas 纯色填充和描边支持 #rgb、#rrggbb 以及逗号分隔、整数颜色通道的 rgba。`createImageData(existing)` 分配相同尺寸的空白像素。参见 [WPT 验收范围](../tools/wpt/README.md)。

| Rust | JS / TS | 结果与边界 |
|---|---|---|
| tasks.host().document() | document | 当前窗口的 Live 挂载树 |
| get_element_by_id | getElementById | 精确匹配，树序首项，缺失时 None / null |
| query_selector、query_selector_all | querySelector、querySelectorAll | 静态结果，树序去重，元素查询排除自身 |
| matches、closest、parent_element | matches、closest、parentElement | closest 包含自身，按需上溯 |
| is_same_node、is_connected | isSameNode、isConnected | 重排保持身份，卸载失效，重新挂载分配新身份。同一组件作用域内按实例复用脚本对象 |
| get_bounding_client_rect | getBoundingClientRect | 最近布局的视口逻辑像素，变换前，可空，不强制重排 |
| `selected_overlay_candidate` | `selectedOverlayCandidate` | Ruvue 宿主扩展。布局后返回最近可见的有序候选，读取从零开始的索引、物理侧和移动前的对齐方式。可为空。见[弹层定位](language.zh-CN.md)。 |
| `overlay_geometry` | `overlayGeometry` | 返回最近可见布局的有效锚点、移位后的弹层框和物理侧。两框均使用像素吸附前的视口 CSS 坐标，未布局或已关闭时为空。 |
| scroll_width | scrollWidth | 只读，按最近布局返回整数 CSS 像素，包含内边距与横向溢出。已挂载但无布局盒时为 0，渲染器无法提供测量时为 None 或 null。 |
| scroll_height | scrollHeight | 只读，按最近布局返回整数 CSS 像素，包含内边距与纵向溢出。已挂载但无布局盒时为 0，渲染器无法提供测量时为 None 或 null。 |
| focus、blur、active_element | focus、blur、activeElement | 焦点操作返回布尔值。只有当前焦点控件可以释放焦点。 |
| scroll_to、scroll_by、scroll_into_view | scrollTo、scrollBy、scrollIntoView | 逻辑像素，位置用 scrollLeft 和 scrollTop，支持 block、inline、behavior，默认 start、nearest、auto。同帧重复操作按当前偏移校正已呈现的几何。完全裁剪时默认调用回退到逐层显示最近边缘，无法保证 start 对齐，平滑或需要其他精确对齐时可能返回 false |
| set_selection_range、selection、select | setSelectionRange、selectionStart / End、select | UTF-16，脚本设置的方向保留至选区端点发生可观察变化，密码输入限制读取 |
| selected_text、insert_text、undo | selectedText、insertText、undo | 编辑器扩展 |
| class_list、computed_style | classList、getComputedStyle | 只读列表与 opacity、zIndex 子集。Rust 的 `computed_style()` 另提供 `width`、`height`（`Option<f32>`），按 `box-sizing` 读取最近提交布局中变换前的 CSS 像素尺寸。没有布局盒时为 `None`，建议在 `after_frame` 中读取。 |
| add_event_listener、remove_event_listener | addEventListener、removeEventListener | Rust 订阅读取事后通知，脚本监听器同步参与派发，见[事件](#事件) |

失焦会取消尚未提交的输入法预编辑。选区使用 UTF-16 偏移，并受原生字素边界约束。非有限滚动坐标按零处理。已挂载但没有 CSS 盒的元素返回零矩形。

选择器支持 ASCII 标签、星号、#id、.class、[id]、空格、子代与逗号，最多 4096 UTF-8 字节。超出子集时 Rust 返回 UnsupportedSelector，JS 抛出 RangeError，诊断 RUVUE-DOM-0012。

工作线程只传实例编号和参数。UI 线程借用 Live 与模板，直接访问 Scene。首次呈现前无可查询节点。队列容量 256，等待 UI 接收的上限为一秒。接收前到期的操作不会执行。接收后等待执行结果，执行时间可能超过一秒。请求失败时两端均返回空结果或 false。通过 Host::take_web_error 或 takeWebError 读取并清除窗口最近一次故障，包括 queueFull、expired、disconnected、unsupportedEvent 和 listenerLimit。调用完成不保证下一帧已经绘制。

## 回调、取消与观察记录

JS 和 TS 可用 `new DOMException(message, name)`，省略参数时消息为空，名称为 `Error`。默认取消原因是 `AbortError`（编号 20），超时是 `TimeoutError`（编号 23）。`abort(undefined)` 与无参取消一致。显式传入的其他值原样保留。首次取消后，`signal.reason` 和 `throwIfAborted()` 使用同一个值。

纯 Rust 使用 `ruvue::events::{AbortController, DomException}`。调用 `abort()` 或 `abort_with_reason(DomException::new("停止", "AbortError"))` 后，`signal.reason()` 和 `signal.throw_if_aborted()` 共享对首次异常的借用。Rust 自定义原因限定为 `DomException`。

CLI 使用同一份能力清单解析名称。查询单个接口可见 owner、requiresVm、timing 和已知限制。示例命令为 ruvue api scrollTo --json 和 ruvue api performance.timeOrigin --json。任务仅保留 Rust 的 after、every 和脚本的 setTimeout、setInterval，允许 1 至 2147483647 毫秒。debounce、throttle 和按键取消属于任务扩展。

窗口在帧、观察记录、输入、剪贴板结果或环境变化就绪时合并通知。Rust 通过 Tasks::on_web_ready(key, &[WebSource::Layout], callback) 按源注册组件回调，空切片订阅所有源，使用 Tasks::cancel 取消。监听几何变化使用 ResizeObserver 或 IntersectionObserver。通用的主动采样属于 Tasks::watch_host 与 ruvue/timers 的 watchHost 扩展，调用者显式指定周期。该原生扩展在 Rust 用 PartialEq 比较，在 JS 用 JSON.stringify 比较。跨语言应使用稳定顺序的 JSON 值，避免非有限数、循环引用和自定义相等规则。回调应读取自己持有的订阅，其他组件也可能触发同一窗口的通知。脚本由所属 Worker 分发，每轮按调度器编号批量消费帧和布局，用户设置的定时器独立执行。同批定时任务之间执行脚本微任务，允许前一个回调通过 Promise 取消后一个回调。组件卸载会释放其信号监听器，其他组件订阅的组合信号仍可接收取消。工作线程交付可晚于实际绘制，不能承诺浏览器的绘制前执行顺序。队列持续满载会推迟通知。响应式修改在批末投影，回调修改 v-if 后，尚未实际卸载的组件仍可能收到本批事件。

每次进入某个目标的捕获或非捕获阶段时，分别取得监听器快照。移除立即生效，新增的监听器可参与本次派发中尚未开始的阶段。函数监听器的 this 指向当前目标，对象监听器的 handleEvent 以该对象为 this。脚本通过 new document.defaultView.AbortController() 创建控制器，向 addEventListener 传入 {signal: controller.signal}，abort() 取消一组监听。支持 aborted、reason 和 throwIfAborted()，也可用窗口上的 AbortSignal.abort(reason)、any(signals) 和 timeout(ms)。支持同一窗口内的组合取消、onabort 和 abort 事件监听与解绑。同一 Worker 内可以跨组件组合信号。消费组件在源组件卸载前调用 any 后，即使延迟注册监听器，仍按原截止时间取消。超时来源按消费作用域保留至到期或作用域释放。跨 Worker 不传递对象身份。信号支持 dispatchEvent。手动派发 abort 只通知监听器，不改变 aborted，也不会移除关联的监听器。控制器取消后仍可在该信号上派发事件。见[派发与取消用例](../tools/events/DispatchJS.rv)。Rust 用 Subscription 的所有权、显式 remove_event_listener 或释放一组句柄管理取消。

当目标的静态类型为 `EventTarget` 时，可直接调用 `addEventListener` 和 `removeEventListener`。
监听器接收 `Event`，其中 `this` 是 `EventTarget`。独立目标也能派发名为 `keydown` 的普通事件，
因此在混合目标上读取键盘字段前，应先检查事件类型。具体元素的键盘监听仍保留字段推断。

同一 Worker 中，可以借用 `document.defaultView.EventTarget.prototype` 上的三个方法。
例如，`methods.dispatchEvent.call(target, event)` 在实际接收者上派发，返回布尔值。
即使接收者来自另一个组件，注册和移除也使用它原有的监听表。目标自身覆盖的同名方法不会被调用。
普通对象和包裹目标的代理对象不能充当接收者。组件卸载会释放其原有监听器。
见[脚本绑定检查](../tools/web-bindings.cjs)。

IntersectionObserver.takeRecords() 消费当前待交付记录，每个目标只保留最新值。PerformanceObserver 支持 observe({entryTypes:["mark","measure"]})、takeRecords() 和 disconnect()。Rust 使用 WebWindow::observe_performance 及返回句柄的 take_records。每窗口最多 256 个性能观察者，每个最多 512 条待交付记录。清除历史时间线不会移除已经入队的记录。

### 画布状态与像素

Canvas 2D 支持 reset、resetTransform、setTransform、transform、setLineDash、arcTo、ellipse 和 roundRect。setTransform 接受六个数值或二维矩阵，Rust 使用 DomMatrix，圆角接受一至四个数字，Rust 使用四角数组。虚线最多 1024 个数字，用 lineDashOffset 读写偏移。沿用绘图方法的布尔接受结果。

Canvas 的 getTransform() 返回二维 DOMMatrix，Rust 对应 DomMatrix，getLineDash() 返回当前虚线。支持 isPointInPath、isPointInStroke、measureText、createImageData、getImageData、putImageData。像素为直通 RGBA8，每次最多 262144 个像素，脚本使用 Uint8ClampedArray。drawImage 的源限于已初始化 2D 上下文的挂载画布，支持目标位置、缩放及裁剪重载。命中、测量、位图和绘制使用 Ruvis 实际画布。

Canvas 状态直接读写 Ruvis。lineCap 接受 butt、round 和 square，lineJoin 接受 miter、round 和 bevel，miterLimit 为有限正数。imageSmoothingEnabled 接受布尔值。globalCompositeOperation 仅支持 source-over、multiply、screen、darken、lighten、difference、exclusion。shadowColor 使用 #rrggbb 或 #rrggbbaa，shadowBlur 使用 Ruvis 的位图像素半径，范围 0 至 4096，shadowOffsetX/Y 的绝对值上限为 1 亿。渲染效果受底层滤镜实现影响。fill 和 clip 接受 nonzero 或 evenodd，Rust 带规则的方法为 fill_with_rule、clip_with_rule。状态随 save 和 restore 一同保存恢复。

### 几何与矩阵

DOMRect 和 DOMRectReadOnly 提供 fromRect 与 toJSON。DOMPoint、DOMPointReadOnly 支持 fromPoint、matrixTransform 和 toJSON。DOMMatrix 与 DOMMatrixReadOnly 限二维，构造函数接受六个系数，fromMatrix 接受 a 到 f，忽略无关应用字段，拒绝 m11 至 m44 矩阵字段和显式 is2D=false，transformPoint 保留点的 z 和 w，平移按 w 加权。Rust 对应 DomPoint 和 DomMatrix。Rust DomRect 是读取时的数值快照，变更几何时请用 DomRect::new 重新计算四条边。矩阵支持 multiply、translate、scale、rotate、flipX、flipY、skewX、skewY、inverse、isIdentity、is2D、toFloat32Array 和 toFloat64Array。scale(x,y,1,ox,oy,0) 对应 Rust scale_at(x,y,ox,oy)。可写矩阵还提供 multiplySelf、preMultiplySelf、translateSelf、rotateSelf、scaleSelf、skewXSelf、skewYSelf、invertSelf。只读对象运算返回新的可写矩阵。运算按右乘返回新矩阵，旋转使用角度，类型化数组按列主序展开为 16 个元素。矩阵奇异、行列式或求逆结果非有限时，Rust 返回 None，脚本抛出 RangeError，原地操作保留原值。未提供 CSS 变换字符串解析、三维矩阵或完整 DOMMatrix 方法集。

### 集合与性能记录

querySelectorAll 的静态集合提供 item、keys、values、entries、forEach 和迭代器，children.namedItem 仅按 id 匹配。PerformanceObserver.supportedEntryTypes 列出 mark 和 measure。performance.mark 的 detail 限可序列化的 JSON，按序列化后的 UTF-8 计算，超过 64 KiB 返回 null 或 None。回调异常进入宿主诊断，后续回调继续执行。

## 各接口的支持范围

以下接口均为部分实现。只使用当前 RVUI。查询建议先运行 ruvue api 方法名 --json，再查看类型声明。所有脚本接口从 ruvue/host 导入 document 或 navigator。窗口对象取 document.defaultView，Rust 使用 host.document().default_view()。

| 范围 | 可用接口和限制 |
|---|---|
| 实例与树 | children、classList 是只读实时视图，Rust 对应 children()、class_list()。每次开始迭代取当前成员。children 只含挂载元素，包含隐藏元素。支持首尾子元素、前后兄弟、contains、isSameNode、ownerDocument、nodeType、nodeName、tagName、localName。只读 textContent 对应 Rust text_content()，按挂载顺序拼接后代文本，不插入分隔符，不读取 aria-label 或编辑器当前值。同一脚本调度器内按窗口和实例号判断身份。跨组件使用 isSameNode，同一组件内重复查询可直接使用 ===。classList 支持 value、keys、values、entries、forEach。 |
| 属性 | getAttribute、hasAttribute 支持 id、class、placeholder、disabled、tabindex、role 和按钮的 name、value。同步监听器读取最近一次挂载的属性。placeholder 缺省与空字符串分开处理。class 来自当前生效的模板类。空 class 与缺失不可区分。模板未保留原始属性全集，因此不提供 dataset、getAttributeNames 或修改方法。 |
| 编辑 | value、textLength 读取非密码编辑器。setSelectionRange 接受 UTF-16 偏移与可选方向。Rust 显式传 app::SelectionDirection。通过 setSelectionRange 指定的方向跟随当前挂载和端点保留。端点改变后按实际锚点判定。字素内部端点可能失败。disabled 表示挂载状态。required 读取表单约束，不把 aria-required 当作必填。checked 读取复选、单选及开关状态，indeterminate 只读复选框的混合状态，其他节点返回空。 |
| 环境 | innerWidth、innerHeight 为逻辑视口。devicePixelRatio、hasFocus()、hidden、visibilityState 依赖桌面窗口快照，缺失返回空。可用 addEventListener 监听窗口 resize、focus、blur 和文档 visibilitychange。Rust 可用 Tasks::on_web_ready 读取 WebWindow::environment() 和 Host::viewport()。变化合并到最新快照，最小化或遮挡导致渲染暂停时，中间状态可能不交付。桌面状态缺失时不推断焦点与可见性。 |
| 输入 | setPointerCapture、hasPointerCapture、releasePointerCapture 直接使用活动 Router。读取事后通知时指针可能已释放。事件含 bubbles、cancelable、isTrusted、timeStamp，以及来源提供的键盘、指针和滚轮字段。 |
| 帧 | requestAnimationFrame 向 Scene 注册一次布局前回调。脚本 setup 在首个视口发布前登记的请求由首次视口通知投递，卸载时清除。Rust 持有 AnimationFrameId，在来源窗口凭引用 take_animation_frame 或 cancel_animation_frame，脚本收到就绪通知后批量取结果。时间戳和 performance.now() 共享窗口单调时钟。实际脚本执行可以晚于绘制。离线预览须通过正数 advanceMs 推进合成时间，同一时间的重复布局不会消费新请求。最多 256 个未取走请求。未使用的编号应 cancelAnimationFrame。Performance 提供 timeOrigin、mark、measure、clearMarks、clearMeasures、getEntries、getEntriesByType 和 getEntriesByName。每窗口保留最近 512 条记录，measure 按名称查找最近标记，缺失返回空。 |
| 滚动 | offsetWidth、offsetHeight 是变换前取整的可见布局盒尺寸，无盒时为空。scrollLeft、scrollTop 可写。Rust 使用 set_scroll_left、set_scroll_top。保留另一轴。scrollTo、scrollBy 支持双数值及含 left、top、behavior 的对象。Rust 使用 app::ScrollOptions。auto 和 instant 直接提交，smooth 使用 Ruvis 的 250 毫秒时间线，减弱动态时立即滚动。新请求中止旧滚动，布尔结果表示请求是否被接受。布局信息来自上次可见布局，无法从滚动范围精确恢复 clientWidth 等尺寸。 |
| 媒体 | matchMedia 返回实时读取 matches 的对象，支持单项 width、height 及 min/max 前缀的 px 值、orientation、prefers-color-scheme 和 prefers-reduced-motion。基于最近呈现的视口，支持 change 监听。不支持的查询返回空并记录 unsupportedMedia。 |
| 观察 | Rust 用 `element.observe` 注册，`take_record` 读取，释放句柄结束。`Resize` 优先比较内容尺寸，缺失时使用边框尺寸。还可选 `BorderBox`、`DevicePixelContentBox`。JS 默认观察内容盒，可改用边框盒或设备像素内容盒。额外字段取决于宿主几何数据。交叉采用矩形裁剪，根为视口或本地元素，`rootMargin` 接受一至四个正、负或零的 px 或 % 值。阈值至多 128 个，默认 0。[TS 声明](../types/ruvue.d.ts)支持相同的盒类型与交叉根。读取可选尺寸字段前应确认宿主已提供测量结果。见[观察器示例与限制](layout-events.md)。 |
| 桌面与画布 | navigator.clipboard.readText / writeText 返回 Promise，仅桌面，写入限 1 MiB。Rust 使用 read_text / write_text 与 take_text_result。canvas.getContext("2d") 仅用于未被原生绘图占用的画布，按首次逻辑尺寸创建位图，与批量绘图互斥。fillStyle 与 strokeStyle 支持 #rrggbb，Rust 用 set_fill_style([r,g,b])。支持 lineWidth、globalAlpha、arc、quadraticCurveTo、bezierCurveTo、fillText、strokeText 及矩形、路径和变换子集，详见类型声明。 |
| 动画 | element.animate([{opacity:0},{opacity:1}],200) 支持 2 至 128 个等距关键帧，opacity 范围为 0 至 1，线性插值，时长为无符号整数毫秒。Rust 使用 OpacityKeyframe 数组或 Vec。运行期支持 currentTime、playState、pause、play、cancel。暂停和运行分别读回 paused 和 running，句柄结束后状态为空。Rust 需持有动画句柄，释放后取消。脚本作用域卸载时取消。结束恢复基础值，无 finished Promise。观察与动画合计最多 512 个资源。 |

资源超限报告 frameLimit 或 resourceLimit。涉及渲染前同步执行、任意 DOM 增删和属性写回的行为均未承诺。实际例子见 [Rust](../examples/host-api/Scoped.rv)、[脚本](../examples/host-api/ScopedScript.rv) 和 [帧与画布](../apps/cli/tests/fixtures/WebFrame.rv)。

## 事件

平台输入依赖宿主提供相应的输入、编辑、激活或动画钩子。按[事件清单](reference/events.zh-CN.md)核对每个事件的接口、默认行为与能力要求。

脚本中，`addEventListener` 和 `removeEventListener` 均返回 `undefined`。同一目标按事件名、回调身份与 capture 去重。once 监听器在调用前移除，可以在回调中再次注册。非被动监听器可以在同步派发期间调用 `preventDefault()` 取消可取消的默认动作。见[同步监听示例](../tools/events/PlatformListenerJS.rv)。

`dispatchEvent(event)` 返回事件是否未被取消。脚本构造的事件不受信任，不触发原生默认动作。元素路径经文档到窗口，`load` 止于文档。文档自身派发也可由窗口捕获。媒体查询列表和取消信号只有目标阶段。回调结束且整次派发完成后，`currentTarget` 为 `null`，`eventPhase` 为 0，`composedPath()` 为空数组。见[主动派发](../tools/events/DispatchJS.rv)和[窗口监听](../tools/events/LocalTargetsJS.rv)。

CLI 的 `api dispatchEvent --json` 用 `rustListener` 描述模板监听器的同步调用，字段与 `capabilities` 中的 `eventContract.standardListener.rust.nestedCustomEvent` 一致。`rust` 字段指向普通任务接口 `Tasks::dispatch_event`，取消结果交给回调。两种写法的执行顺序见[嵌套派发](event-dispatch.zh-CN.md#嵌套派发与编辑器暂态值)。

Rust 模板回调可在派发期间同步取消。通过 `Kind` 和 `Options` 建立的 `Subscription` 独立持有身份，`drain` 读取已发生的通知，无法再取消默认动作。显式解绑或释放订阅可停止通知。动态 scroll 与 scrollend 在同一目标共用原生观察器。

## 原生能力

桌面窗口、剪贴板、绘图、触摸、虚拟集合、诊断和动画保留独立接口。Rust 使用具名方法，脚本通过元素的 native 调用，票据由 take_result 或 takeResult 消费一次。Drawing 拾取按实例提交，返回 Rust Reply::Pick 或脚本 status 为 pick 的结果，value 包含世界坐标 point 和可空的 shape。定时器使用 Tasks 和 ruvue/timers。[双语教程](guide/script-host.zh-CN.md)包含实际示例。

## 验证

[场景](../tools/host-api.py)覆盖原生、QuickJS、V8。[浏览器对照](../tools/web-contract.py)验证选择器、几何与 Rust Router。[类型检查](../tools/web-api-contract.ts)覆盖正反例。详见[接口规范](web-api-standard.zh-CN.md)。

## 二维绘图与导出

Rust 使用 app::TextAlign、app::TextBaseline 和 set_font。JS 和 TS 通过 ctx.textAlign、ctx.textBaseline 和 ctx.font 设置。支持 left、center、right 以及 top、middle、alphabetic、bottom。字体简写只接受可选的 normal、bold 或 1 至 1000 的数字字重、正 px 字号及逗号分隔的字体列表。忽略不支持的脚本赋值，Rust 返回 false。measureText 返回宽度、字体升降和 actualBoundingBoxLeft、Right、Ascent、Descent。边界取自 Ruvis 的墨迹测量，包括底层重建滤波范围。

```ts
const view = document.defaultView
const el = document.getElementById("plot")
const ctx = el?.getContext("2d")
if (ctx && el) {
  const paint = ctx.createLinearGradient(0, 0, 120, 0)
  if (paint) {
    paint.addColorStop(0, "#1166cc")
    paint.addColorStop(1, "#55bbff")
    ctx.fillStyle = paint
  }
  ctx.setTransform(new view.DOMMatrixReadOnly().translate(4, 6).rotateSelf(5))
  const triangle = new view.Path2D()
  triangle.moveTo(0, 0)
  triangle.lineTo(120, 0)
  triangle.lineTo(0, 40)
  triangle.closePath()
  ctx.fill(triangle)
  el.toBlob(blob => { if (blob) console.log(blob.type, blob.size) })
}
```

- createLinearGradient、createRadialGradient、createConicGradient 调用 Ruvis Gradient。角度使用弧度。渐变支持 #rrggbb 和 #rrggbbaa，停止位置为 0 到 1。创建和使用必须在同一挂载画布，最多 256 个渐变，每个最多 256 个停止点。渐变随画布卸载回收，reset 清空画布状态，仍可再次使用已有渐变。Rust 通过 set_fill_gradient、set_stroke_gradient 和 CanvasGradient::add_color_stop 操作，读取结果为 CanvasStyle。
- Path2D 仅支持空构造、rect、moveTo、lineTo、quadraticCurveTo、bezierCurveTo、closePath 与 fill、stroke、clip 重载。Rust 通过 WebWindow::new_path_2d 取得受所有权管理的句柄，使用 fill_path、stroke_path、clip_path。路径保留在窗口的 Ruvis PathBuilder 中，绘制使用当前画布变换。每窗口最多 256 条活动路径，构造命令受 4096 个路径动词限制。脚本作用域释放时清理其路径，提供 FinalizationRegistry 的引擎还可以提前回收。未提供 SVG 字符串、addPath 或路径命中重载。
- 已初始化的二维画布可调用 toDataURL 和 toBlob，支持 PNG、JPEG、WebP，受 Ruvis 编码特性限制。JPEG 使用黑底，默认质量 0.92。未知脚本 MIME 回退 PNG。位图最多 262144 个像素。快照和编码同步执行，脚本 toBlob 在后续组件任务交付结果，卸载取消交付。失败返回或交付 null。CanvasBlob 仅提供 type、size、bytes()、arrayBuffer()。Rust 使用 WebElement::to_blob、to_data_url 和 ImageFormat 同步取值。

## 调用契约与调度

查询构造器时使用 `ruvue api DOMMatrix --json`。kind 为 constructor 时在 jsTs 指定路径上使用 new。static 为静态成员，method 和 property 需在对应 owner 实例上调用或读取。rust 为空代表没有直接等价的 Rust 成员。类型和绑定测试按 CLI 的 members 逐项核对。

桌面合并 Worker 忙碌期间的待交付时钟。单次任务在调用前删除，同一周期任务最多保留一次待交付通知。混合组件同一快照内同延时的任务共用时钟，按注册顺序检查回调是否仍有效。离线预览通过有界通知通道等待 Worker 回复及同步 Web 请求，保留结算截止时间。取消信号可跨组件用于监听，组合信号只在有消费者时反向订阅源。卸载释放无消费者的超时，仍被其他监听器使用的信号继续传播。

## Canvas 原生批量绘制

标准方法仍同步返回。已取得 2D 上下文后，JS 和 TS 可通过原生扩展一次提交 1 至 128 条几何命令。

~~~ts
const canvas = document.getElementById("plot")
if (canvas?.getContext("2d")) {
  const ok = canvas.native.submitCanvas(["begin", {move:[0,0]}, {line:[10,10]}, "stroke"])
}
~~~

命令范围见 CanvasStep。批次按顺序使用当前路径、样式和变换，绘制后至多同步场景一次。空批次、超限、非有限坐标或非法命令返回 false，在绘制前拒绝整批。成功后可立即读回。已有的 native.canvas 提交独立完整帧，返回异步票据，两种模式不能混用。

Rust 的 WebElement::submit_canvas 接管 Vec<Paint>，一次跨线程请求。持有本地 Ruvis Canvas2D 的代码可用 ruvue::paint_canvas(&mut canvas, &commands) 借用切片，无需 VM、队列或复制命令。调用方负责同步到场景。

## Canvas 坐标与绘制

`viewport()?.scale` 表示每个场景逻辑单位对应的物理像素数。坐标换算保留亚像素，窗口的 `devicePixelRatio` 用于读取显示信息。原生绘制表面的逻辑尺寸乘以场景缩放后向上取整。Web Canvas 在首次创建上下文时对未变换的逻辑尺寸四舍五入。ImageData 使用位图像素坐标，不受 DPI 和当前变换影响。

Rust 与 JS/TS 的 `[a,b,c,d,e,f]` 将点映射为 `(ax + cy + e, bx + dy + f)`。Canvas 按调用顺序右乘变换矩阵，旋转使用弧度。DOMMatrix 旋转使用角度。批内符合条件的连续不透明整像素矩形共用一次 Skia 表面包装。状态变更保持原有顺序。录制、裁剪、阴影及小数边缘沿用路径绘制。
