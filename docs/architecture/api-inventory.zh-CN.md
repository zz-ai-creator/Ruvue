# 双入口迁移盘点

对应[编程模型决策](programming-model.zh-CN.md)。宿主修订 14。分组表用于标准归属和测试计划。实际开放范围由 Lite 策略、Rust 签名及目标平台能力共同限定。

## 查询与证据

表中的“未测”是没有加载运行证据时的静态初值。执行 `python tools/web-seal.py --core` 复用原有工作区测试，在 `target/lite-behavior.json` 展开逐成员结果。同目录的 `.log` 保留原始测试输出。使用 `python tools/api_lite_report.py --verify target/lite-behavior.json` 校验当前源码、计划、目标环境、原始日志和结果。运行后提交会改变基准提交号，需要在新提交上重新采集。缺失、重复、忽略或失败的登记测试会阻断封版。

```text
ruvue api lite --json
ruvue api rust.App.get_all_windows --json
ruvue api electron.BrowserWindow.constructor.options.width --json
ruvue api electron.Menu.buildFromTemplate.items.items.label --json
ruvue api electron.BrowserWindow.setSize --platform linux --arguments '[800,600]' --json
```

`lite` 列出两个门面的类型、显式固有方法、命名字段、公开枚举变体和已发布成员的参数约束。首个 items 是 Rust 参数名，第二个 items 表示数组元素。Rust 反查只说明归属，不授予调用权限。公开的原生辅助方法、队列事件、未放行的标准候选与可调用子集分开。宏展开、trait 实现及门面外的内部模块不在这份签名清单中。

只有经审核的限定名称、匹配的完整参数和目标驱动前提才会返回 allow。省略平台时采用 CLI 所在系统，交叉构建必须显式指定 windows、macos 或 linux。矩阵中的 true 只说明已登记的平台前提满足，不保证每个桌面会话有观测值，不能作为实机验证记录。Rust 占位符不验证真实对象身份。

匹配度仅对登记的断言组计算。WPT 数据、Rust 子集测试和模拟桌面驱动分别标注。只测试失败分支、队列投递或参数路由的成员也只对相应断言计分。未执行的成员不计分，不能由测试得分推断与浏览器或 Electron 全量行为等价。

## 命名与迁移审计

下表用标准查询键关联现有 CLI 的 rust 字段。现有列只摘录本次快照，目标列采用[统一命名规则](programming-model.zh-CN.md)。查询键保留标准拼写，不生成第二套 Rust 调用。目标路径不表示已经开放。

| 查询键 | 当前 Rust 登记 | 目标 Rust 表达式 | 迁移动作 |
|---|---|---|---|
| `Document.getElementById` | `tasks.host().document().get_element_by_id` | `document.get_element_by_id(id)` | 保留方法，整理对象获取路径 |
| `Window.requestAnimationFrame` | `Window.request_animation_frame` | `window.request_animation_frame(callback)` | 类型收敛到 `web::Window` |
| `Element.getBoundingClientRect` | `Element.get_bounding_client_rect` | `element.get_bounding_client_rect()` | 类型收敛到 `web::Element`，保留布局时序限制 |
| `DOMRect` | `DomRect::new` | `web::DomRect::new(x, y, width, height)` | 保留缩写分词 |
| `Element.toDataURL` | `Element::to_data_url` | `canvas.to_data_url(…)` | 保留 url 分词，限定 Canvas 类型 |

桌面命令单独评估。例如 `title` 仅在行为满足 `BrowserWindow.setTitle` 时开放 `set_title`。`close` 的拼写相同也必须验证同步取消。选项字段按 Rust 规则分词，事件名和 CSS、HTML、Vue 源码不做重写。切换时删除旧导出，逐项核对公开签名、接收者和生成代码，禁止根据查询键批量推断可用性。

## 展示范围先于标准归属

按[三库共同边界](programming-model.zh-CN.md)审定目标。表中的“范围外”优先于旧 CLI 登记。例如 Clipboard.readText 和 Clipboard.writeText 当前登记为 partial，但不再作为通用 API 迁移。编辑控件的复制粘贴另按交互验收。历史 278 项用于跟踪迁移，不是目标分母。Windows 托盘、单层弹出菜单已开放最小子集，系统选择界面暂缓。

| 规范模块 | 声明接口或类别 | 状态 | 成员或查询键 | 单项匹配度 |
|---|---|---|---|---|
| [html](https://html.spec.whatwg.org/multipage/media.html) | 媒体播放 | 暂缓 | `HTMLVideoElement` `HTMLAudioElement` | 不适用 |
| [fetch](https://fetch.spec.whatwg.org/) | WindowOrWorkerGlobalScope | 范围外 | `Window.fetch` | 不适用 |
| [node/fs](https://nodejs.org/api/fs.html) | Node 文件系统 | 范围外 | `node:fs` | 不适用 |
| [electron/net](https://github.com/electron/electron/blob/v45.8.3/docs/api/net.md) | 网络 | 范围外 | `net` | 不适用 |

## Web API Lite

[Web IDL](https://webidl.spec.whatwg.org/) 定义接口描述语言和部分基础类型。具体成员按 [WebRef](https://github.com/w3c/webref) 的 `@webref/idl@3.88.3` 快照归属到声明它的规范、接口或 mixin。链接供查阅，验收以固定快照为准。每个反引号内的键独立计量，同一行仅合并展示相同状态。当前 278 个 CLI 键中 271 项可关联到 Web 规范，另 7 项单列。没有已证实完全匹配的成员。

- **部分** 表示存在 Rust 能力且 CLI 标为 partial。缺少的行为仍然不支持。**计划** 表示标准入口尚未交付。**不支持** 表示已确认缺口。**暂缓、范围外** 不承诺实现。表外成员一律未评估，不得推定支持，也不计为实测失败。
- 查询键沿用当前 CLI 分组，声明接口列指出规范来源。表单以代表性控件归类，不表示所有 Element 可用。NodeList 的迭代操作及 FontFaceSet.has 来自 IDL 的 iterable 和 setlike。继承成员按接收对象分别验证。
- `Window.getComputedStyle.live` 为活值行为缺口的审计标识，不是上游属性。`Element.getBoundingClientRect` 尚有上一帧、变换及可空差异。`Element.animate` 限 opacity 和线性关键帧。`Element.addEventListener` 的异步观察不能实现同步取消。详见[行为边界](programming-model.zh-CN.md)。
- CSS Fonts 3 的 `@font-face`、描述符及字体匹配按 CSS 规则另验，不混入 CSS Font Loading 的 IDL 成员分母。字体项须经 F0–F5 才能升级。

| 规范模块 | 声明接口或类别 | 状态 | 成员或查询键 | 单项匹配度 |
|---|---|---|---|---|
| [clipboard-apis](https://w3c.github.io/clipboard-apis/) | Clipboard | 范围外 | `Clipboard.readText` `Clipboard.writeText` | 不适用 |
| [url](https://url.spec.whatwg.org/) | URL | 部分 | `URL` `URL.parse` `URL.canParse` `URL.href` `URL.origin` `URL.protocol` `URL.username` `URL.password` `URL.host` `URL.hostname` `URL.port` `URL.pathname` `URL.search` `URL.searchParams` `URL.hash` `URL.toJSON` | 未测 |
| [url](https://url.spec.whatwg.org/) | URLSearchParams | 部分 | `URLSearchParams` `URLSearchParams.size` `URLSearchParams.append` `URLSearchParams.delete` `URLSearchParams.get` `URLSearchParams.getAll` `URLSearchParams.has` `URLSearchParams.set` `URLSearchParams.sort` | 未测 |
| [css-font-loading](https://drafts.csswg.org/css-font-loading-3/) | FontFace | 范围外 | `FontFace.unicodeRange` `FontFace.featureSettings` `FontFace.variationSettings` `FontFace.display` `FontFace.sizeAdjust` `FontFace.ascentOverride` `FontFace.descentOverride` `FontFace.lineGapOverride` | 不适用 |
| [css-font-loading](https://drafts.csswg.org/css-font-loading-3/) | FontFace | 部分 | `FontFace` `FontFace.family` | 未测 |
| [css-font-loading](https://drafts.csswg.org/css-font-loading-3/) | FontFace | 计划 | `FontFace.style` `FontFace.weight` `FontFace.status` `FontFace.load` `FontFace.loaded` | 未测 |
| [css-font-loading](https://drafts.csswg.org/css-font-loading-3/) | FontFaceSet | 部分 | `FontFaceSet.add` `FontFaceSet.has` `FontFaceSet.delete` | 未测 |
| [css-font-loading](https://drafts.csswg.org/css-font-loading-3/) | FontFaceSet | 计划 | `FontFaceSet` `FontFaceSet.clear` `FontFaceSet.load` `FontFaceSet.check` `FontFaceSet.status` `FontFaceSet.ready` `FontFaceSet.onloading` `FontFaceSet.onloadingdone` `FontFaceSet.onloadingerror` | 未测 |
| [css-font-loading](https://drafts.csswg.org/css-font-loading-3/) | FontFaceSource | 部分 | `Document.fonts` | 未测 |
| [cssom](https://drafts.csswg.org/cssom-1/) | Window | 不支持 | `Window.getComputedStyle.live` | 不适用 |
| [cssom](https://drafts.csswg.org/cssom-1/) | Window | 部分 | `Window.getComputedStyle` | 未测 |
| [cssom-view](https://drafts.csswg.org/cssom-view-1/) | Document | 不支持 | `Document.elementFromPoint` | 不适用 |
| [cssom-view](https://drafts.csswg.org/cssom-view-1/) | Element | 不支持 | `Element.clientWidth` `Element.clientHeight` | 不适用 |
| [cssom-view](https://drafts.csswg.org/cssom-view-1/) | Element | 部分 | `Element.getBoundingClientRect` `Element.scrollBy` `Element.scrollHeight` `Element.scrollIntoView` `Element.scrollLeft` `Element.scrollTo` `Element.scrollTop` `Element.scrollWidth` | 未测 |
| [cssom-view](https://drafts.csswg.org/cssom-view-1/) | HTMLElement | 部分 | `Element.offsetHeight` `Element.offsetWidth` | 未测 |
| [cssom-view](https://drafts.csswg.org/cssom-view-1/) | Window | 部分 | `Window.devicePixelRatio` `Window.innerHeight` `Window.innerWidth` `Window.matchMedia` | 未测 |
| [cssom](https://drafts.csswg.org/cssom/) | CSSStyleDeclaration | 部分 | `CSSStyleDeclaration.getPropertyValue` `CSSStyleDeclaration.getPropertyPriority` `CSSStyleDeclaration.setProperty` `CSSStyleDeclaration.removeProperty` | 未测 |
| [dom](https://dom.spec.whatwg.org/) | DOMTokenList | 部分 | `DOMTokenList.add` `DOMTokenList.remove` `DOMTokenList.toggle` `DOMTokenList.contains` `DOMTokenList.item` `DOMTokenList.value` | 未测 |
| [cssom](https://drafts.csswg.org/cssom/) | Element | 部分 | `Element.style` | 未测 |
| [dom](https://dom.spec.whatwg.org/) | AbortController | 部分 | `AbortController` `AbortController.abort` `AbortController.signal` | 未测 |
| [dom](https://dom.spec.whatwg.org/) | AbortSignal | 部分 | `AbortSignal` `AbortSignal.aborted` `AbortSignal.reason` `AbortSignal.throwIfAborted` | 未测 |
| [dom](https://dom.spec.whatwg.org/) | Document | 不支持 | `Document.createElement` | 不适用 |
| [dom](https://dom.spec.whatwg.org/) | Element | 不支持 | `Element.getAttributeNames` `Element.setAttribute` `Element.removeAttribute` | 不适用 |
| [dom](https://dom.spec.whatwg.org/) | Element | 部分 | `Element.classList` `Element.className` `Element.closest` `Element.getAttribute` `Element.hasAttribute` `Element.id` `Element.localName` `Element.matches` `Element.tagName` | 未测 |
| [dom](https://dom.spec.whatwg.org/) | EventTarget | 部分 | `Element.addEventListener` `Element.dispatchEvent` `Element.removeEventListener` | 未测 |
| [dom](https://dom.spec.whatwg.org/) | HTMLCollection | 部分 | `HTMLCollection.namedItem` | 未测 |
| [dom](https://dom.spec.whatwg.org/) | MutationObserver | 不支持 | `MutationObserver` | 不适用 |
| [dom](https://dom.spec.whatwg.org/) | Node | 不支持 | `Node.appendChild` `Node.removeChild` | 不适用 |
| [dom](https://dom.spec.whatwg.org/) | Node | 部分 | `Element.contains` `Element.isConnected` `Element.isSameNode` `Element.nodeName` `Element.nodeType` `Element.ownerDocument` `Element.parentElement` `Element.textContent` | 未测 |
| [dom](https://dom.spec.whatwg.org/) | NodeList | 部分 | `NodeList.entries` `NodeList.forEach` `NodeList.item` `NodeList.keys` `NodeList.values` | 未测 |
| [dom](https://dom.spec.whatwg.org/) | NonDocumentTypeChildNode | 部分 | `Element.nextElementSibling` `Element.previousElementSibling` | 未测 |
| [dom](https://dom.spec.whatwg.org/) | NonElementParentNode | 部分 | `Document.getElementById` | 未测 |
| [dom](https://dom.spec.whatwg.org/) | ParentNode | 部分 | `Document.querySelector` `Document.querySelectorAll` `Element.childElementCount` `Element.children` `Element.firstElementChild` `Element.lastElementChild` `Element.querySelector` `Element.querySelectorAll` | 未测 |
| [fullscreen](https://fullscreen.spec.whatwg.org/) | DocumentOrShadowRoot | 部分 | `Document.fullscreenElement` | 未测 |
| [geometry](https://drafts.csswg.org/geometry-1/) | DOMMatrix | 部分 | `DOMMatrix` `DOMMatrix.a` `DOMMatrix.b` `DOMMatrix.c` `DOMMatrix.d` `DOMMatrix.e` `DOMMatrix.f` `DOMMatrix.fromMatrix` `DOMMatrix.invertSelf` `DOMMatrix.multiplySelf` `DOMMatrix.preMultiplySelf` `DOMMatrix.rotateSelf` `DOMMatrix.scaleSelf` `DOMMatrix.skewXSelf` `DOMMatrix.skewYSelf` `DOMMatrix.translateSelf` | 未测 |
| [geometry](https://drafts.csswg.org/geometry-1/) | DOMMatrixReadOnly | 部分 | `DOMMatrix.flipX` `DOMMatrix.flipY` `DOMMatrix.inverse` `DOMMatrix.is2D` `DOMMatrix.isIdentity` `DOMMatrix.multiply` `DOMMatrix.rotate` `DOMMatrix.scale` `DOMMatrix.skewX` `DOMMatrix.skewY` `DOMMatrix.toFloat32Array` `DOMMatrix.toFloat64Array` `DOMMatrix.transformPoint` `DOMMatrix.translate` `DOMMatrixReadOnly` `DOMMatrixReadOnly.a` `DOMMatrixReadOnly.b` `DOMMatrixReadOnly.c` `DOMMatrixReadOnly.d` `DOMMatrixReadOnly.e` `DOMMatrixReadOnly.f` `DOMMatrixReadOnly.flipX` `DOMMatrixReadOnly.flipY` `DOMMatrixReadOnly.fromMatrix` `DOMMatrixReadOnly.inverse` `DOMMatrixReadOnly.is2D` `DOMMatrixReadOnly.isIdentity` `DOMMatrixReadOnly.multiply` `DOMMatrixReadOnly.rotate` `DOMMatrixReadOnly.scale` `DOMMatrixReadOnly.skewX` `DOMMatrixReadOnly.skewY` `DOMMatrixReadOnly.toFloat32Array` `DOMMatrixReadOnly.toFloat64Array` `DOMMatrixReadOnly.transformPoint` `DOMMatrixReadOnly.translate` | 未测 |
| [geometry](https://drafts.csswg.org/geometry-1/) | DOMPoint | 部分 | `DOMPoint` `DOMPoint.fromPoint` `DOMPoint.w` `DOMPoint.x` `DOMPoint.y` `DOMPoint.z` | 未测 |
| [geometry](https://drafts.csswg.org/geometry-1/) | DOMPointReadOnly | 部分 | `DOMPoint.matrixTransform` `DOMPoint.toJSON` `DOMPointReadOnly` `DOMPointReadOnly.fromPoint` `DOMPointReadOnly.matrixTransform` `DOMPointReadOnly.toJSON` `DOMPointReadOnly.w` `DOMPointReadOnly.x` `DOMPointReadOnly.y` `DOMPointReadOnly.z` | 未测 |
| [geometry](https://drafts.csswg.org/geometry-1/) | DOMRect | 部分 | `DOMRect` `DOMRect.fromRect` `DOMRect.height` `DOMRect.width` `DOMRect.x` `DOMRect.y` | 未测 |
| [geometry](https://drafts.csswg.org/geometry-1/) | DOMRectReadOnly | 部分 | `DOMRect.bottom` `DOMRect.left` `DOMRect.right` `DOMRect.toJSON` `DOMRect.top` `DOMRectReadOnly` `DOMRectReadOnly.bottom` `DOMRectReadOnly.fromRect` `DOMRectReadOnly.height` `DOMRectReadOnly.left` `DOMRectReadOnly.right` `DOMRectReadOnly.toJSON` `DOMRectReadOnly.top` `DOMRectReadOnly.width` `DOMRectReadOnly.x` `DOMRectReadOnly.y` | 未测 |
| [hr-time](https://w3c.github.io/hr-time/) | Performance | 部分 | `Performance.now` `Performance.timeOrigin` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | AnimationFrameProvider | 部分 | `Window.cancelAnimationFrame` `Window.requestAnimationFrame` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | CanvasCompositing | 部分 | `CanvasRenderingContext2D.globalAlpha` `CanvasRenderingContext2D.globalCompositeOperation` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | CanvasDrawImage | 部分 | `CanvasRenderingContext2D.drawImage` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | CanvasDrawPath | 部分 | `CanvasRenderingContext2D.beginPath` `CanvasRenderingContext2D.clip` `CanvasRenderingContext2D.fill` `CanvasRenderingContext2D.isPointInPath` `CanvasRenderingContext2D.isPointInStroke` `CanvasRenderingContext2D.stroke` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | CanvasFillStrokeStyles | 部分 | `CanvasRenderingContext2D.createConicGradient` `CanvasRenderingContext2D.createLinearGradient` `CanvasRenderingContext2D.createRadialGradient` `CanvasRenderingContext2D.fillStyle` `CanvasRenderingContext2D.strokeStyle` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | CanvasGradient | 部分 | `CanvasGradient.addColorStop` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | CanvasImageData | 部分 | `CanvasRenderingContext2D.createImageData` `CanvasRenderingContext2D.getImageData` `CanvasRenderingContext2D.putImageData` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | CanvasImageSmoothing | 部分 | `CanvasRenderingContext2D.imageSmoothingEnabled` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | CanvasPath | 部分 | `CanvasRenderingContext2D.arc` `CanvasRenderingContext2D.arcTo` `CanvasRenderingContext2D.bezierCurveTo` `CanvasRenderingContext2D.closePath` `CanvasRenderingContext2D.ellipse` `CanvasRenderingContext2D.lineTo` `CanvasRenderingContext2D.moveTo` `CanvasRenderingContext2D.quadraticCurveTo` `CanvasRenderingContext2D.rect` `CanvasRenderingContext2D.roundRect` `Path2D.bezierCurveTo` `Path2D.closePath` `Path2D.lineTo` `Path2D.moveTo` `Path2D.quadraticCurveTo` `Path2D.rect` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | CanvasPathDrawingStyles | 部分 | `CanvasRenderingContext2D.getLineDash` `CanvasRenderingContext2D.lineCap` `CanvasRenderingContext2D.lineDashOffset` `CanvasRenderingContext2D.lineJoin` `CanvasRenderingContext2D.lineWidth` `CanvasRenderingContext2D.miterLimit` `CanvasRenderingContext2D.setLineDash` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | CanvasRect | 部分 | `CanvasRenderingContext2D.clearRect` `CanvasRenderingContext2D.fillRect` `CanvasRenderingContext2D.strokeRect` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | CanvasShadowStyles | 部分 | `CanvasRenderingContext2D.shadowBlur` `CanvasRenderingContext2D.shadowColor` `CanvasRenderingContext2D.shadowOffsetX` `CanvasRenderingContext2D.shadowOffsetY` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | CanvasState | 部分 | `CanvasRenderingContext2D.reset` `CanvasRenderingContext2D.restore` `CanvasRenderingContext2D.save` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | CanvasText | 部分 | `CanvasRenderingContext2D.fillText` `CanvasRenderingContext2D.measureText` `CanvasRenderingContext2D.strokeText` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | CanvasTextDrawingStyles | 部分 | `CanvasRenderingContext2D.font` `CanvasRenderingContext2D.textAlign` `CanvasRenderingContext2D.textBaseline` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | CanvasTransform | 部分 | `CanvasRenderingContext2D.getTransform` `CanvasRenderingContext2D.resetTransform` `CanvasRenderingContext2D.rotate` `CanvasRenderingContext2D.scale` `CanvasRenderingContext2D.setTransform` `CanvasRenderingContext2D.transform` `CanvasRenderingContext2D.translate` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | Document | 部分 | `Document.defaultView` `Document.hasFocus` `Document.hidden` `Document.visibilityState` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | DocumentOrShadowRoot | 部分 | `Document.activeElement` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | Element | 不支持 | `Element.innerHTML` | 不适用 |
| [html](https://html.spec.whatwg.org/multipage/) | HTMLCanvasElement | 部分 | `Element.getContext` `Element.toBlob` `Element.toDataURL` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | HTMLElement | 部分 | `Element.click` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | HTMLInputElement | 部分 | `Element.checked` `Element.disabled` `Element.indeterminate` `Element.placeholder` `Element.readOnly` `Element.required` `Element.select` `Element.selectionDirection` `Element.selectionEnd` `Element.selectionStart` `Element.setSelectionRange` `Element.value` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | HTMLOrSVGOrMathMLElement | 不支持 | `Element.dataset` | 不适用 |
| [html](https://html.spec.whatwg.org/multipage/) | HTMLOrSVGOrMathMLElement | 部分 | `Element.blur` `Element.focus` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | HTMLTextAreaElement | 部分 | `Element.textLength` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | Path2D | 部分 | `Path2D` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | Window | 部分 | `document` | 未测 |
| [html](https://html.spec.whatwg.org/multipage/) | WindowOrWorkerGlobalScope | 部分 | `Window.clearInterval` `Window.clearTimeout` `Window.setInterval` `Window.setTimeout` | 未测 |
| [intersection-observer](https://w3c.github.io/IntersectionObserver/) | IntersectionObserver | 部分 | `IntersectionObserver` `IntersectionObserver.takeRecords` | 未测 |
| [performance-timeline](https://w3c.github.io/performance-timeline/) | Performance | 部分 | `Performance.getEntries` `Performance.getEntriesByName` `Performance.getEntriesByType` | 未测 |
| [performance-timeline](https://w3c.github.io/performance-timeline/) | PerformanceObserver | 部分 | `PerformanceObserver` `PerformanceObserver.supportedEntryTypes` | 未测 |
| [pointerevents](https://w3c.github.io/pointerevents/) | Element | 部分 | `Element.hasPointerCapture` `Element.releasePointerCapture` `Element.setPointerCapture` | 未测 |
| [resize-observer](https://drafts.csswg.org/resize-observer-1/) | ResizeObserver | 部分 | `ResizeObserver` | 未测 |
| [user-timing](https://w3c.github.io/user-timing/) | Performance | 部分 | `Performance.clearMarks` `Performance.clearMeasures` `Performance.mark` `Performance.measure` | 未测 |
| [web-animations](https://drafts.csswg.org/web-animations-1/) | Animatable | 部分 | `Element.animate` | 未测 |
| [webidl](https://webidl.spec.whatwg.org/) | DOMException | 部分 | `DOMException` `DOMException.code` `DOMException.message` `DOMException.name` | 未测 |

## Electron API Lite

参照 [Electron v45.8.3](https://github.com/electron/electron/tree/v45.8.3/docs/api) 的模块和继承关系，不归入 Web IDL。`BrowserWindow` 继承的窗口成员按 BaseWindow 归类。`.event.` 是审计键，事件名取最后一段。当前 electron 入口只开放经审核的 Lite 子集。底层窗口命令已有对应能力也不能直接视为通过。close 须测同步取消与 closed 次数，screen 须测 DIP 和混合缩放，通用剪贴板不纳入。Node、Chromium、预加载及开发者工具整体排除。WebContents 整体排除，焦点编辑两个候选成员见下表。

| 规范模块 | 声明接口或类别 | 状态 | 成员或查询键 | 单项匹配度 |
|---|---|---|---|---|
| [electron/app](https://github.com/electron/electron/blob/v45.8.3/docs/api/app.md) | 事件 | 部分 | `app.event.window-all-closed` `app.event.ready` `app.event.before-quit` `app.event.will-quit` `app.event.quit` | 未测 |
| [electron/app](https://github.com/electron/electron/blob/v45.8.3/docs/api/app.md) | 成员 | 部分 | `app.on` `app.once` `app.off` `app.isReady` `app.whenReady` `app.quit` | 未测 |
| [electron/event](https://github.com/electron/electron/blob/v45.8.3/docs/api/structures/event.md) | 成员 | 部分 | `Event.preventDefault` `Event.defaultPrevented` | 未测 |
| [electron/base-window](https://github.com/electron/electron/blob/v45.8.3/docs/api/base-window.md) | 事件 | 部分 | `BrowserWindow.event.closed` | 未测 |
| [electron/base-window](https://github.com/electron/electron/blob/v45.8.3/docs/api/base-window.md) | 成员 | 部分 | `BrowserWindow.on` `BrowserWindow.once` `BrowserWindow.off` `BrowserWindow.setTitle` `BrowserWindow.getBounds` `BrowserWindow.getContentBounds` `BrowserWindow.setBounds` `BrowserWindow.getSize` `BrowserWindow.setSize` `BrowserWindow.getPosition` `BrowserWindow.setPosition` `BrowserWindow.setFullScreen` `BrowserWindow.show` `BrowserWindow.hide` `BrowserWindow.focus` `BrowserWindow.minimize` `BrowserWindow.restore` `BrowserWindow.maximize` `BrowserWindow.unmaximize` `BrowserWindow.setResizable` `BrowserWindow.isVisible` `BrowserWindow.isFocused` `BrowserWindow.isMinimized` `BrowserWindow.isMaximized` `BrowserWindow.isFullScreen` `BrowserWindow.getParentWindow` `BrowserWindow.getChildWindows` `BrowserWindow.close` `BrowserWindow.destroy` `BrowserWindow.isDestroyed` `BrowserWindow.getContentSize` `BrowserWindow.setContentSize` | 未测 |
| [electron/base-window](https://github.com/electron/electron/blob/v45.8.3/docs/api/base-window.md) | 成员 | 部分 | `BrowserWindow.getTitle` `BrowserWindow.setMinimumSize` `BrowserWindow.setMaximumSize` `BrowserWindow.isResizable` | 未测 |
| [electron/base-window](https://github.com/electron/electron/blob/v45.8.3/docs/api/base-window.md) | 成员 | 部分 | `BrowserWindow.center` `BrowserWindow.setAlwaysOnTop` `BrowserWindow.isAlwaysOnTop` `BrowserWindow.setSkipTaskbar` `BrowserWindow.setIcon` | 未测 |
| [electron/base-window](https://github.com/electron/electron/blob/v45.8.3/docs/api/base-window.md) | 成员 | 候选 | `BrowserWindow.setOpacity` | 未测 |
| [electron/browser-window](https://github.com/electron/electron/blob/v45.8.3/docs/api/browser-window.md) | 事件 | 部分 | `BrowserWindow.event.ready-to-show` `BrowserWindow.event.close` | 未测 |
| [electron/browser-window](https://github.com/electron/electron/blob/v45.8.3/docs/api/browser-window.md) | 成员 | 部分 | `BrowserWindow.constructor` `BrowserWindow.getAllWindows` `BrowserWindow.fromId` `BrowserWindow.id` | 未测 |
| [electron/clipboard](https://github.com/electron/electron/blob/v45.8.3/docs/api/clipboard.md) | 成员 | 范围外 | `clipboard.readText` `clipboard.writeText` | 不适用 |
| [electron/dialog](https://github.com/electron/electron/blob/v45.8.3/docs/api/dialog.md) | 成员 | 暂缓 | `dialog.showOpenDialog` | 不适用 |
| [electron/global-shortcut](https://github.com/electron/electron/blob/v45.8.3/docs/api/global-shortcut.md) | 模块 | 范围外 | `global-shortcut` | 不适用 |
| [electron/ipc-main](https://github.com/electron/electron/blob/v45.8.3/docs/api/ipc-main.md) | 模块 | 范围外 | `ipc-main` | 不适用 |
| [electron/ipc-renderer](https://github.com/electron/electron/blob/v45.8.3/docs/api/ipc-renderer.md) | 模块 | 范围外 | `ipc-renderer` | 不适用 |
| [electron/menu](https://github.com/electron/electron/blob/v45.8.3/docs/api/menu.md) | 成员 | 部分 | `Menu.buildFromTemplate` `Menu.popup` | 未测 |
| [electron/native-image](https://github.com/electron/electron/blob/v45.8.3/docs/api/native-image.md) | 模块 | 暂缓 | `native-image` | 不适用 |
| [electron/native-theme](https://github.com/electron/electron/blob/v45.8.3/docs/api/native-theme.md) | 事件 | 部分 | `nativeTheme.event.updated` | 未测 |
| [electron/native-theme](https://github.com/electron/electron/blob/v45.8.3/docs/api/native-theme.md) | 成员 | 部分 | `nativeTheme.shouldUseDarkColors` | 未测 |
| [electron/notification](https://github.com/electron/electron/blob/v45.8.3/docs/api/notification.md) | 模块 | 暂缓 | `notification` | 不适用 |
| [electron/screen](https://github.com/electron/electron/blob/v45.8.3/docs/api/screen.md) | 事件 | 部分 | `screen.event.display-added` `screen.event.display-removed` `screen.event.display-metrics-changed` | 未测 |
| [electron/screen](https://github.com/electron/electron/blob/v45.8.3/docs/api/screen.md) | 成员 | 部分 | `screen.getPrimaryDisplay` `screen.getAllDisplays` `screen.getDisplayNearestPoint` `screen.getDisplayMatching` `screen.getCursorScreenPoint` | 未测 |
| [electron/session](https://github.com/electron/electron/blob/v45.8.3/docs/api/session.md) | 模块 | 范围外 | `session` | 不适用 |
| [electron/shell](https://github.com/electron/electron/blob/v45.8.3/docs/api/shell.md) | 模块 | 范围外 | `shell` | 不适用 |
| [electron/structures/display](https://github.com/electron/electron/blob/v45.8.3/docs/api/structures/display.md) | 成员 | 部分 | `Display.id` `Display.bounds` `Display.workArea` `Display.scaleFactor` | 未测 |
| [electron/tray](https://github.com/electron/electron/blob/v45.8.3/docs/api/tray.md) | 成员 | 部分 | `Tray.constructor` `Tray.setToolTip` `Tray.setContextMenu` `Tray.destroy` `Tray.isDestroyed` | 未测 |
| [electron/web-contents](https://github.com/electron/electron/blob/v45.8.3/docs/api/web-contents.md) | 模块 | 范围外 | `web-contents` | 不适用 |

## 编辑能力优先归入标准入口

以下为候选去向。原查询键只记录现状，不在标准入口保留旧别名。先核对 Web 的对象与操作，再核对 Electron 的应用命令。仅以行为等价为迁移依据。

| 现有键 | Web 优先路径 | Electron 对应 | 迁移判定 |
|---|---|---|---|
| `Element.selectedText` | [HTML 表单选区](https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#textFieldSelection) 的 value、selectionStart、selectionEnd | [context-menu 的 selectionText](https://www.electronjs.org/docs/latest/api/web-contents#event-context-menu) 仅是事件快照 | 普通 input、textarea 优先用现有控件成员和 UTF-16 边界取值。验证空选区、反向、代理对、输入法预编辑和密码保护。不能用菜单快照代替控件实时读取 |
| `Element.insertText` | [setRangeText](https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#dom-textarea/input-setrangetext) 负责表单范围替换 | [webContents.insertText](https://www.electronjs.org/docs/latest/api/web-contents#contentsinserttexttext) 面向焦点编辑 | 范围替换与模拟输入分开。验证失焦、只读、选区、输入事件、撤销历史及完成通知。现有布尔值和 65536 字节限制不得当成异步完成保证 |
| `Element.undo` | [Input Events](https://www.w3.org/TR/input-events-2/) 的 historyUndo 描述输入意图，不能触发撤销 | [webContents.undo](https://www.electronjs.org/docs/latest/api/web-contents#contentsundo) 或 [MenuItem 的 undo 角色](https://www.electronjs.org/docs/latest/api/menu-item) | 优先核对焦点编辑命令，验证空历史、跨窗口焦点、只读、事件顺序和撤销边界。菜单角色仅适用于菜单 |

证据见[宿主编辑分派](../../crates/ruvue-backend-ruvis/src/emit/web.inc)和[控件查询](../../crates/ruvue-backend-ruvis/src/renderer.rs)。标准行为由 Ruvue 适配，底层复用同一原生编辑器与撤销历史，不复制一套编辑状态。以上仅评估必要成员，不引入浏览器进程、导航或完整 WebContents。不要为补齐命名引入过时的 execCommand。

| 规范模块 | 声明接口或类别 | 状态 | 成员或查询键 | 单项匹配度 |
|---|---|---|---|---|
| [html](https://html.spec.whatwg.org/multipage/) | HTMLInputElement、HTMLTextAreaElement | 候选 | `HTMLInputElement.setRangeText` `HTMLTextAreaElement.setRangeText` | 未测 |
| [electron/web-contents](https://github.com/electron/electron/blob/v45.8.3/docs/api/web-contents.md) | 焦点编辑子集 | 候选 | `webContents.insertText` `webContents.undo` | 未测 |

## 原生扩展

| 规范模块 | 声明接口或类别 | 状态 | 成员或查询键 | 单项匹配度 |
|---|---|---|---|---|
| native | Ruvue | 原生 | `Element.insertText` `Element.overlayGeometry` `Element.selectedOverlayCandidate` `Element.selectedText` `Element.undo` `takeWebError` `watchHost` | 不适用 |

两个 overlay 成员、takeWebError、watchHost 在 CLI 登记为 native。其余三个编辑操作目前登记为 partial，审计排除其通用 Element 标准身份。原始 274 partial、4 native 的统计保持不变。

## 单项匹配度与证据

执行 `python tools/api_lite_report.py` 展开本页的分组表。每个键独立输出模块、声明来源、状态、测量状态和 score。候选为待决策的映射。未测与不适用均返回 null。运行结果不改写人工审定的支持状态，也不用于自动开放 API。

1. 迁移时先提交每项的固定用例清单。`--plan plan.json` 接受对象，键为表中唯一查询键，值为非空用例 ID 数组。每个 ID 绑定一条可追溯断言及交付路径，覆盖成功、异常、参数边界、时序和生命周期。适用时 RVUI 和静态交付各有独立 ID。仅允许已实现的部分或支持项。清单须独立评审，不得见到结果后删除失败项。
2. 同一清单加 `--run run.json` 计算。输入字段为 digest（上一步输出的清单与本页摘要）、commit（被测提交的完整 SHA）、platform、evidence（原始报告位置）、results（查询键到用例 ID 到 pass、fail 或 skip 的映射）。每个环境单独出表。调用方须验证原始报告、提交和平台，脚本只校验输入一致性。摘要覆盖盘点、策略、Rust 声明快照、CLI 行为定义和用例计划。摘要变化必须重新采集。
3. 固定清单全部执行才显示 `100 × passed / total`。漏跑或跳过标不完整，完全未跑标未测，不缩小分母。重复键、未知结果和过期摘要拒绝。报告保留通过数、已测数和计划数。100% 仅表示该版 Lite 断言全过，不证明完整上游兼容。支持率与匹配度分开，明确排除项仍在清单中可查。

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
