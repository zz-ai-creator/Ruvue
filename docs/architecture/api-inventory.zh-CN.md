# 双入口迁移盘点

对应[编程模型决策](programming-model.zh-CN.md)。固定于 standard-api 的 bfb7b926，原生宿主修订 10。本表是一次性审计记录，不参与生成、运行或能力判定。

## 命名与迁移审计

下表用标准查询键关联现有 CLI 的 rust 字段。现有列只摘录本次快照，目标列采用[统一命名规则](programming-model.zh-CN.md)。查询键保留标准拼写，不生成第二套 Rust 调用。目标路径不表示已经开放。

| 查询键 | 当前 Rust 登记 | 目标 Rust 表达式 | 迁移动作 |
|---|---|---|---|
| `Document.getElementById` | `tasks.host().document().get_element_by_id` | `document.get_element_by_id(id)` | 保留方法，整理对象获取路径 |
| `Window.requestAnimationFrame` | `WebWindow.request_animation_frame` | `window.request_animation_frame(callback)` | 类型收敛到 `web::Window` |
| `Element.getBoundingClientRect` | `WebElement.get_bounding_client_rect` | `element.get_bounding_client_rect()` | 类型收敛到 `web::Element`，保留布局时序限制 |
| `DOMRect` | `DomRect::new` | `web::DomRect::new(x, y, width, height)` | 保留缩写分词 |
| `Element.toDataURL` | `WebElement::to_data_url` | `canvas.to_data_url(…)` | 保留 url 分词，限定 Canvas 类型 |

桌面命令单独评估。例如 `title` 仅在行为满足 `BrowserWindow.setTitle` 时开放 `set_title`。`close` 的拼写相同也必须验证同步取消。选项字段按 Rust 规则分词，事件名和 CSS、HTML、Vue 源码不做重写。切换时删除旧导出，逐项核对公开签名、接收者和生成代码，禁止根据查询键批量推断可用性。

## 已登记的 Web 查询键

从同工作树现有 CLI 的 `ruvue api --json` 读取 contracts，document 数据与[随库能力清单](../reference/capabilities.json)一致。共 278 项，274 partial、4 native，未登记 standard。按迁移去向分组，逐项保留原查询键。分组不承诺所有成员已经满足目标行为。Rust 签名与时序仍查原契约。

| 归属或待拆分语义 | 数量 | 现有查询键 |
|---|---:|---|
| AbortController | 3 | `AbortController` `AbortController.abort` `AbortController.signal` |
| AbortSignal | 4 | `AbortSignal` `AbortSignal.aborted` `AbortSignal.reason` `AbortSignal.throwIfAborted` |
| CanvasGradient | 1 | `CanvasGradient.addColorStop` |
| CanvasRenderingContext2D | 58 | `CanvasRenderingContext2D.arc` `CanvasRenderingContext2D.arcTo` `CanvasRenderingContext2D.beginPath` `CanvasRenderingContext2D.bezierCurveTo` `CanvasRenderingContext2D.clearRect` `CanvasRenderingContext2D.clip` `CanvasRenderingContext2D.closePath` `CanvasRenderingContext2D.createConicGradient` `CanvasRenderingContext2D.createImageData` `CanvasRenderingContext2D.createLinearGradient` `CanvasRenderingContext2D.createRadialGradient` `CanvasRenderingContext2D.drawImage` `CanvasRenderingContext2D.ellipse` `CanvasRenderingContext2D.fill` `CanvasRenderingContext2D.fillRect` `CanvasRenderingContext2D.fillStyle` `CanvasRenderingContext2D.fillText` `CanvasRenderingContext2D.font` `CanvasRenderingContext2D.getImageData` `CanvasRenderingContext2D.getLineDash` `CanvasRenderingContext2D.getTransform` `CanvasRenderingContext2D.globalAlpha` `CanvasRenderingContext2D.globalCompositeOperation` `CanvasRenderingContext2D.imageSmoothingEnabled` `CanvasRenderingContext2D.isPointInPath` `CanvasRenderingContext2D.isPointInStroke` `CanvasRenderingContext2D.lineCap` `CanvasRenderingContext2D.lineDashOffset` `CanvasRenderingContext2D.lineJoin` `CanvasRenderingContext2D.lineTo` `CanvasRenderingContext2D.lineWidth` `CanvasRenderingContext2D.measureText` `CanvasRenderingContext2D.miterLimit` `CanvasRenderingContext2D.moveTo` `CanvasRenderingContext2D.putImageData` `CanvasRenderingContext2D.quadraticCurveTo` `CanvasRenderingContext2D.rect` `CanvasRenderingContext2D.reset` `CanvasRenderingContext2D.resetTransform` `CanvasRenderingContext2D.restore` `CanvasRenderingContext2D.rotate` `CanvasRenderingContext2D.roundRect` `CanvasRenderingContext2D.save` `CanvasRenderingContext2D.scale` `CanvasRenderingContext2D.setLineDash` `CanvasRenderingContext2D.setTransform` `CanvasRenderingContext2D.shadowBlur` `CanvasRenderingContext2D.shadowColor` `CanvasRenderingContext2D.shadowOffsetX` `CanvasRenderingContext2D.shadowOffsetY` `CanvasRenderingContext2D.stroke` `CanvasRenderingContext2D.strokeRect` `CanvasRenderingContext2D.strokeStyle` `CanvasRenderingContext2D.strokeText` `CanvasRenderingContext2D.textAlign` `CanvasRenderingContext2D.textBaseline` `CanvasRenderingContext2D.transform` `CanvasRenderingContext2D.translate` |
| Clipboard | 2 | `Clipboard.readText` `Clipboard.writeText` |
| DOMException | 4 | `DOMException` `DOMException.code` `DOMException.message` `DOMException.name` |
| DOMMatrix | 30 | `DOMMatrix` `DOMMatrix.a` `DOMMatrix.b` `DOMMatrix.c` `DOMMatrix.d` `DOMMatrix.e` `DOMMatrix.f` `DOMMatrix.flipX` `DOMMatrix.flipY` `DOMMatrix.fromMatrix` `DOMMatrix.inverse` `DOMMatrix.invertSelf` `DOMMatrix.is2D` `DOMMatrix.isIdentity` `DOMMatrix.multiply` `DOMMatrix.multiplySelf` `DOMMatrix.preMultiplySelf` `DOMMatrix.rotate` `DOMMatrix.rotateSelf` `DOMMatrix.scale` `DOMMatrix.scaleSelf` `DOMMatrix.skewX` `DOMMatrix.skewXSelf` `DOMMatrix.skewY` `DOMMatrix.skewYSelf` `DOMMatrix.toFloat32Array` `DOMMatrix.toFloat64Array` `DOMMatrix.transformPoint` `DOMMatrix.translate` `DOMMatrix.translateSelf` |
| DOMMatrixReadOnly | 22 | `DOMMatrixReadOnly` `DOMMatrixReadOnly.a` `DOMMatrixReadOnly.b` `DOMMatrixReadOnly.c` `DOMMatrixReadOnly.d` `DOMMatrixReadOnly.e` `DOMMatrixReadOnly.f` `DOMMatrixReadOnly.flipX` `DOMMatrixReadOnly.flipY` `DOMMatrixReadOnly.fromMatrix` `DOMMatrixReadOnly.inverse` `DOMMatrixReadOnly.is2D` `DOMMatrixReadOnly.isIdentity` `DOMMatrixReadOnly.multiply` `DOMMatrixReadOnly.rotate` `DOMMatrixReadOnly.scale` `DOMMatrixReadOnly.skewX` `DOMMatrixReadOnly.skewY` `DOMMatrixReadOnly.toFloat32Array` `DOMMatrixReadOnly.toFloat64Array` `DOMMatrixReadOnly.transformPoint` `DOMMatrixReadOnly.translate` |
| DOMPoint | 8 | `DOMPoint` `DOMPoint.fromPoint` `DOMPoint.matrixTransform` `DOMPoint.toJSON` `DOMPoint.w` `DOMPoint.x` `DOMPoint.y` `DOMPoint.z` |
| DOMPointReadOnly | 8 | `DOMPointReadOnly` `DOMPointReadOnly.fromPoint` `DOMPointReadOnly.matrixTransform` `DOMPointReadOnly.toJSON` `DOMPointReadOnly.w` `DOMPointReadOnly.x` `DOMPointReadOnly.y` `DOMPointReadOnly.z` |
| DOMRect | 11 | `DOMRect` `DOMRect.bottom` `DOMRect.fromRect` `DOMRect.height` `DOMRect.left` `DOMRect.right` `DOMRect.toJSON` `DOMRect.top` `DOMRect.width` `DOMRect.x` `DOMRect.y` |
| DOMRectReadOnly | 11 | `DOMRectReadOnly` `DOMRectReadOnly.bottom` `DOMRectReadOnly.fromRect` `DOMRectReadOnly.height` `DOMRectReadOnly.left` `DOMRectReadOnly.right` `DOMRectReadOnly.toJSON` `DOMRectReadOnly.top` `DOMRectReadOnly.width` `DOMRectReadOnly.x` `DOMRectReadOnly.y` |
| Document | 9 | `Document.activeElement` `Document.defaultView` `Document.fullscreenElement` `Document.getElementById` `Document.hasFocus` `Document.hidden` `Document.querySelector` `Document.querySelectorAll` `Document.visibilityState` |
| EventTarget | 3 | `Element.addEventListener` `Element.dispatchEvent` `Element.removeEventListener` |
| Element | 29 | `Element.animate` `Element.childElementCount` `Element.children` `Element.classList` `Element.className` `Element.closest` `Element.firstElementChild` `Element.getAttribute` `Element.getBoundingClientRect` `Element.hasAttribute` `Element.hasPointerCapture` `Element.id` `Element.lastElementChild` `Element.localName` `Element.matches` `Element.nextElementSibling` `Element.previousElementSibling` `Element.querySelector` `Element.querySelectorAll` `Element.releasePointerCapture` `Element.scrollBy` `Element.scrollHeight` `Element.scrollIntoView` `Element.scrollLeft` `Element.scrollTo` `Element.scrollTop` `Element.scrollWidth` `Element.setPointerCapture` `Element.tagName` |
| HTMLElement | 5 | `Element.blur` `Element.click` `Element.focus` `Element.offsetHeight` `Element.offsetWidth` |
| 表单控件分型 | 13 | `Element.checked` `Element.disabled` `Element.indeterminate` `Element.placeholder` `Element.readOnly` `Element.required` `Element.select` `Element.selectionDirection` `Element.selectionEnd` `Element.selectionStart` `Element.setSelectionRange` `Element.textLength` `Element.value` |
| Node 语义 | 8 | `Element.contains` `Element.isConnected` `Element.isSameNode` `Element.nodeName` `Element.nodeType` `Element.ownerDocument` `Element.parentElement` `Element.textContent` |
| HTMLCanvasElement | 3 | `Element.getContext` `Element.toBlob` `Element.toDataURL` |
| 原生扩展 | 7 | `Element.insertText` `Element.overlayGeometry` `Element.selectedOverlayCandidate` `Element.selectedText` `Element.undo` `takeWebError` `watchHost` |
| HTMLCollection | 1 | `HTMLCollection.namedItem` |
| IntersectionObserver | 2 | `IntersectionObserver` `IntersectionObserver.takeRecords` |
| NodeList | 5 | `NodeList.entries` `NodeList.forEach` `NodeList.item` `NodeList.keys` `NodeList.values` |
| Path2D | 7 | `Path2D` `Path2D.bezierCurveTo` `Path2D.closePath` `Path2D.lineTo` `Path2D.moveTo` `Path2D.quadraticCurveTo` `Path2D.rect` |
| Performance | 9 | `Performance.clearMarks` `Performance.clearMeasures` `Performance.getEntries` `Performance.getEntriesByName` `Performance.getEntriesByType` `Performance.mark` `Performance.measure` `Performance.now` `Performance.timeOrigin` |
| PerformanceObserver | 2 | `PerformanceObserver` `PerformanceObserver.supportedEntryTypes` |
| ResizeObserver | 1 | `ResizeObserver` |
| Window | 11 | `Window.cancelAnimationFrame` `Window.clearInterval` `Window.clearTimeout` `Window.devicePixelRatio` `Window.getComputedStyle` `Window.innerHeight` `Window.innerWidth` `Window.matchMedia` `Window.requestAnimationFrame` `Window.setInterval` `Window.setTimeout` |
| document | 1 | `document` |

原生扩展组中两个 overlay 成员及 takeWebError、watchHost 已标 native。其余三个编辑操作登记为 partial，但不得按通用 Element 标准成员发布。Node 和 EventTarget 表示共享行为，不要求构造两套树或对象继承链。

## 另行登记的宿主面

以下各集合有语义交集，不与 278 相加。事件名保留原表顺序，字段、触发条件与取消性逐项查 eventContract.events。

### nativeHost.native（14）

`announce` `collection` `copy` `cut` `draw` `listen` `measure` `motion` `next_frame` `paint` `paste` `pick` `profile` `report`

### nativeHost.rustTasks（17）

`after` `every` `debounce` `throttle` `cancel` `pending` `after_frame` `on_notify` `after_action` `set_timeout_action` `watch_host` `on_web_ready` `listen_document` `click` `dispatch_event` `latest` `ordered`

### nativeHost.window.commands（16）

`title` `minimize` `maximize` `restore` `visible` `focus` `close` `fullscreen` `decorations` `resizable` `resize` `limits` `monitor` `drag` `redraw` `updateInterval`

### eventContract.events（76）

`click` `auxclick` `contextmenu` `pointerdown` `pointermove` `pointerup` `pointerover` `pointerout` `pointercancel` `gotpointercapture` `lostpointercapture` `pointerenter` `pointerleave` `dblclick` `mousedown` `mouseup` `mousemove` `mouseover` `mouseout` `mouseenter` `mouseleave` `wheel` `keydown` `keyup` `focus` `blur` `focusin` `focusout` `scroll` `scrollend` `beforeinput` `input` `change` `select` `selectionchange` `compositionstart` `compositionupdate` `compositionend` `copy` `cut` `paste` `submit` `reset` `invalid` `formdata` `beforetoggle` `toggle` `cancel` `close` `dragstart` `drag` `dragend` `dragenter` `dragover` `drop` `dragleave` `load` `error` `abort` `resize` `transitionrun` `transitionstart` `transitionend` `transitioncancel` `animationstart` `animationiteration` `animationend` `animationcancel` `search` `selectstart` `touchstart` `touchmove` `touchend` `touchcancel` `fullscreenchange` `fullscreenerror`
