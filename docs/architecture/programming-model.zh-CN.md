# Ruvue 整体编程模型

**首批引用与桌面命令已迁移。** 原始审计基线为 standard-api 的 bfb7b926。当前文档由 tasks.host().document() 获取，默认视图由 document.default_view() 获取。当前桌面窗口由 tasks.host().browser_window() 获取可克隆的弱句柄。创建、客户区尺寸、标题、全屏和关闭请求均区分受理与完成，详见[原生宿主](../guide/native-host.zh-CN.md)。当前使用方法见[挂载 API](../web-api.zh-CN.md)和[原生宿主](../guide/native-host.zh-CN.md)，现状与迁移范围见[逐项盘点](api-inventory.zh-CN.md)。本决策不解除功能冻结。

[标准归属、所有权与字体底座审计](display-scope-audit.zh-CN.md) 记录现有能力、验证证据和迁移前置条件。

[展示资源访问与 URL 契约审计](display-resources.zh-CN.md) 说明标准 URL、包内资源、应用授权与字体声明的边界。

## 三库共同边界：仅展示与必要交互

Ruvis、Ruvue、Rufluent 只承担界面呈现、直接交互及二者必要的生命周期。此限制优先于标准对齐和已有能力迁移。新增能力默认不纳入，须说明具体界面场景、最小成员集合、资源释放点和可验证的行为。即使属于 Web 或 Electron，或底层已有实现，也不能单凭这一点纳入。

| 归属 | 允许的最小职责 | 不承担 |
|---|---|---|
| Ruvis | 绘制、文字排版、合成、窗口、输入、无障碍所需的原生能力。按需优先委托 Skia | 浏览器环境、媒体播放引擎、通用系统服务 |
| Ruvue | HTML、CSS、Vue 的展示子集，文档、布局、事件、编辑、动画、窗口及显示器。菜单和托盘限可见界面与交互事件 | 文件读写、目录遍历、网络请求、下载、存储、进程控制、通用 IPC、后台任务平台 |
| Rufluent | 可复用组件、主题、交互、可访问性。通过属性接收展示数据，通过事件回传意图 | 业务数据获取、持久化、账户与业务流程、代应用执行命令 |
| 应用 | 自选 Rust 库或自行实现所有非展示能力，提供数据、资源和必要的回调 | 无须经过三库提供的文件、网络或服务包装层 |

- **资源边界。** 可消费已打包资源、字节或原生句柄。CSS 的 url 仅解析到受支持的资源标识，不自动打开任意路径或发起请求。构建工具读取工程输入不构成对应用开放文件 API。字体、图片解码限渲染所需。
- **保守纳入。** 暂不实现 `<video>`、`<audio>`、流媒体、采集或播放控制。应用可自行解码并提交已有 Surface 能消费的帧。文件选择对话框仅为待评估的交互，最多返回选择或取消，实际读写始终由应用完成。
- **交互边界。** 保留聚焦控件的复制、剪切、粘贴、撤销和输入法。通用系统剪贴板读写、Shell、全局快捷键不纳入。App 仅管理界面启动、窗口关闭与界面循环结束。帧调度、计时和诊断只服务 UI，禁止扩展成通用执行器。
- **迁移处置。** SA0–SA7 先按成员标明保留、暂缓或移出，再判断标准归属。SA26、SA35 移除通用剪贴板目标，SA36–SA37 只评估展示子集。SA43 报告单列范围外项，不以这些项拉低或抬高匹配度。历史实现仅作审计证据，后续移出时同步迁移调用方和测试，不留兼容别名。本次不删除代码。

## 两个标准入口

当前可用范围见[多窗口运行时](ap-model.zh-CN.md)和机器契约。下表是职责规划。共享服务和 Signal 由 `ruvue::app` 提供，属于原生状态机制。

应用按操作对象选入口。页面内容使用 `ruvue::web`，桌面应用和系统窗口使用 `ruvue::electron`。Lite 表示有明确边界的规范子集，不增加 lite 模块、运行时或第三个窗口入口。Vue 只规定组件、模板与响应式语法。应用仍是原生 Rust，使用同一份状态、逻辑树和渲染资源，无需浏览器、Node 或脚本引擎。

| 想做什么 | 目标对象 | 边界 |
|---|---|---|
| 查询元素、编辑、滚动、监听、测量、加载字体 | `web::Document`、`web::Element`、`document.fonts()` | 当前挂载文档 |
| 读视口、媒体条件、请求绘制帧 | `web::Window`，由 `document.default_view()` 取得 | 当前文档视图，尺寸为 CSS px |
| 创建、移动、关闭、最大化应用窗口 | `electron::App`、`electron::BrowserWindow` | 原生窗口生命周期，位置和大小为 DIP |
| 显示器、系统主题、系统对话框 | `electron::Screen`、`Display`、`NativeTheme`、`Dialog` | 应用级或按父窗口授权 |
| GPU、Drawing、Surface、虚拟网格、诊断、Tasks | 各自已有原生模块 | 独立扩展，不冒用两套标准名称 |

目标用法示意，仅表达对象来源，不是当前可编译示例。

```rust
use ruvue::{electron, web};

fn find_editor(document: &web::Document) -> Option<web::Element> {
    document.get_element_by_id("editor")
}

fn close(window: &electron::BrowserWindow) -> Result<(), electron::WindowError> {
    window.close()
}
```

组件作用域由挂载上下文提供 document 与对应的 window，普通 Rust 函数显式借用所需对象。桌面入口由应用启动上下文提供，按需传给组件。禁止用进程全局“当前窗口”、线程最后一次挂载或焦点窗口推断文档。重新挂载替换文档，不替换仍存活的桌面窗口。关闭窗口释放所属文档和回调，旧令牌不能命中新实例。应用级服务按应用释放。

## 标准术语与 Rust 命名

Web 和 Electron 决定术语、对象归属和可观察行为。Rust 方法、函数、变量、模块和结构体字段使用 `snake_case`，类型、trait 和枚举变体使用 `PascalCase`。保留原有动词和词序，例如 `querySelector` 对应 `query_selector`，禁止改称 `find_node`。每项能力只公开一种 Rust 拼写。

| 标准名称 | 目标 Rust 写法 | 规则 |
|---|---|---|
| `document.getElementById("editor")` | `document.get_element_by_id("editor")` | 保留 get 和 id |
| `window.requestAnimationFrame(callback)` | `window.request_animation_frame(callback)` | 保留标准动作及对象 |
| `DOMRect`、`DOMException`、`FontFaceSet` | `DomRect`、`DomException`、`FontFaceSet` | 连续缩写按词处理，数字维度保留 2D 等既有写法 |
| `document.activeElement`、`element.scrollTop` | `document.active_element()`、`element.scroll_top()` | 实时属性用同名读取方法，不额外增加 get |
| `element.scrollTop = y` | `element.set_scroll_top(y)` | 仅可写属性提供 set_ 方法，遵守原属性写入行为 |
| `new BrowserWindow(options)`、`win.setTitle(title)` | `BrowserWindow::new(options)`、`win.set_title(title)` | 构造器使用 new，已有标准方法仅分词 |
| `app.whenReady()`、`screen.getPrimaryDisplay()` | `app.when_ready()`、`screen.get_primary_display()` | 就绪使用回调，屏幕查询同步读取观测 |
| `nativeTheme`、`backgroundColor` | `native_theme`、`background_color` | Rust 对象变量和选项字段分词，外部协议键照原样传输 |

普通值使用字段，关键字用 `r#type` 等原始标识符。重载、缩写或属性写入出现同名冲突时先审定参数类型及语义，不能自动合并不同操作。尚未解决的项保持未开放。迁移不提供 camelCase 别名、旧路径转发或重复的 getter。

**语法和字符串保持原样。** CSS 使用 `@font-face`、`font-family`、`--brandColor` 和 `:focus-visible`，HTML 使用 `tabindex`，Vue 使用 `v-model`、`:class`、`@click.stop`。只对 Rust 标识符分词。例如 CSSOM 的 `setProperty` 在 Rust 中写作 `set_property("font-family", value)`。事件字符串 `DOMContentLoaded`、`ready-to-show` 和协议枚举字符串不参与转换。

验收按标准名核对上游语义，按 Rust 名核对公开声明、CLI 示例、补全与编译。两种名称指向同一份成员记录。负例覆盖旧路径、别名、错误缩写和错误事件字符串，分别验证编译失败或实际行为。不得为保留旧拼写关闭 Rust 命名检查。

## 当前实现与差距

[门面](../../crates/ruvue/src/lib.rs) 尚无两个目标模块。根层公开 app、events、graphics、surface、Handle、Context、图片加载与绘制函数，另外导出 ruvis、ruvue_runtime、serde 和 serde_json。prepared!、run!、app! 属启动与构建接口。迁移只为标准能力保留一个公开路径，生成代码依赖移入明确的实现边界。原生图形、图片与启动能力按实际用途保留。

| 当前来源 | 实际行为及风险 | 迁移决定 |
|---|---|---|
| [引用](../../crates/ruvue-runtime/src/app/references.rs) | `tasks.host().document()`、Document、Element、Window 绑定 Host 和实例身份 | 公开 Document、Element、Window，复用原句柄。节点比较依据所属文档及实例，不凭 id 或样式相等 |
| [宿主](../../crates/ruvue-runtime/src/app.rs) | `Host::browser_window()` 获取当前窗口弱句柄，NativeContext 的 window 访问宿主资源 | 命令类型留内部。窗口访问和文档视图分离，禁止把命令布尔值当成执行成功 |
| [监听器生成](../../crates/ruvue-compiler/src/rust/listener.rs) | 按 web::Element 或完整限定路径识别参数，模板同步监听与订阅 drain 的时机不同 | 类型识别、生成路径和运行时派发一起切换。测试限定路径、同名业务类型、捕获和同步取消 |
| [桌面句柄](../../crates/ruvue-runtime/src/app/windows.rs) 与 [宿主生成](../../crates/ruvue-backend-ruvis/src/emit/desktop.inc) | WindowLease、WindowInfo、WindowSnapshot、Monitor、BrowserWindowOptions 按同入口和独立 Worker 管理。latest 快照、异步消息和受限父子关系不能直接满足 Electron | 保持单一资源所有者。基于窗口身份验证权限及关闭状态，禁止把快照当同步系统查询 |
| [CLI](../../apps/cli/src/web_api.rs) | 接口登记混合构造器、成员、观察扩展及原生操作。同步读取可能只取上次提交值 | 标准名、Rust 路径、可用性、数值单位、时序及验证证据分别登记 |
| [事件契约](../events-standard.zh-CN.md) | 事件清单含多个接口与宿主触发条件 | 事件字段、来源、传播与默认动作逐项验证，事件名存在不代表所有控件均能触发 |

宿主修订 14 下，Web 请求队列容量 256，接受期限 1000 ms，接受后仍可能等待 UI。桌面事件容量 128，须具备 desktop-events 能力。窗口数上限 64，消息上限 65536 字节。保留现有限制的诊断，不能将其解释为上游标准保证。锁内不调用用户回调，不能让等待 UI 的线程同时承担完成该请求所需的派发。

## Web IDL Lite

[Web IDL](https://webidl.spec.whatwg.org/) 规定类型与参数转换。行为由 [DOM](https://dom.spec.whatwg.org/)、[HTML](https://html.spec.whatwg.org/)、[CSSOM View](https://drafts.csswg.org/cssom-view/) 等各自规范决定。标准术语按上表映射，Rust 类型系统承担约束。

- 接口和构造器使用 Rust 类型及关联函数，属性访问遵守上述 Rust 命名规则。字典用具名结构，联合与枚举穷举分支。区分缺省、显式 null、空串和零。三态参数用明确枚举。重载按规范参数集合确定，不用 JSON 猜测。
- 合法空值用 Option，可抛操作用 Result，可同时发生两者时用 Result<Option<T>, E>。区分类型转换失败、DOMException 名称和宿主故障。选择器无匹配返回空，非法语法报 SyntaxError。失效宿主不得伪装成无匹配。
- 逐成员记录数值范围、取整、Clamp、非有限值及越界行为。DOMString 与 USVString 分开，Rust str 无法表示孤立代理项，无法保真时明确限制。选区以 UTF-16 码元为准，不能把字节偏移外泄。
- 只读几何与可写几何分开约束。句柄克隆共享身份，值型快照遵循规范的独立性。列表区分静态 NodeList 和动态 HTMLCollection。共享底层存储不得改变可观察结果。
- 异步用可等待的 Rust 结果，记录发起、完成、取消及卸载时序。丢弃等待者不隐式取消共享资源。AbortSignal 只中止明确关联的工作。拒绝伪造 JS 品牌检查、realm、原型链和微任务队列。

| 范围 | 目标与判定条件 |
|---|---|
| DOM 与 HTML | 保留声明式树所有权。querySelectorAll 按树序静态返回，closest 含自身。区分 Node、Element、HTMLElement、具体表单项及 Canvas 的可用成员，通过已有节点身份提供类型检查。focus、click、编辑及默认动作按元素判定 |
| 事件 | EventTarget 按类型、回调身份、capture 去重及解绑。监听令牌显式可移除，卸载清理。测试 once、passive、signal、重入与传播。同步派发返回取消结果，异步 Subscription::drain 仅观察，不能追溯取消 |
| 几何与样式 | DOMRect 以视口 CSS px 表示，应用滚动和变换。当前 getBoundingClientRect 可缺失，getComputedStyle 读已有样式快照。未满足同步布局或活值要求前维持 partial，标记所属帧，不以零值补缺 |
| 帧、计时与观察 | rAF 一次消费，同帧同时间基准，重入排下帧，取消和卸载清理。定时器不驱动固定帧轮询。Resize、Intersection、Performance 分开规定回调阶段、批次、阈值及 takeRecords 范围，现有合并记录不得声称完整队列 |
| 绘制与动画 | Canvas2D、Path2D、Gradient、像素读写遵守状态栈、资源归属与快照语义。CanvasBatch 留原生。当前 animate 仅 opacity、2–128 个关键帧、线性与无符号毫秒。未验证的 ready、finished、滚动时间线及 CSS 动画对象不承诺 |
| 编辑与性能 | 仅保留编辑控件直接交互和 UI 性能观测。通用 Clipboard 不作为交付目标 |

**首批只交付应用字节字体的创建、集合注册、查询和撤销。其余为设计候选，以下描述不授予调用权限。** [CSS Fonts 3](https://www.w3.org/TR/css-fonts-3/) 负责声明、匹配、字重、样式与回退。[CSS Font Loading 3](https://www.w3.org/TR/css-font-loading-3/) 负责 FontFace、FontFaceSet 和加载事件。首批候选为应用提供的字体字节、文档字体集合、load、check、ready、status、loading、loadingdone、loadingerror。CSS 连接的条目由样式表管理，手动注册条目由集合管理。共用字体资源不跨文档泄露注册。

check 判断给定文本是否还需要加载字体，不能证明指定字体存在或已实际命中。ready 等相关字体加载和必要布局结束，不保证全部成功。新加载周期重新取得完成信号，失败集合在 loadingdone 后报告 loadingerror。视觉验收另核对字体文件摘要、实际命中字形与回退。Ruvue 管理文档注册、匹配和失效，Ruvis 仅提供已有原生字体和绘制能力。网络、系统字体枚举、未验证格式与描述符保持未支持。

继续冻结现有未支持项，包括 dataset、getAttributeNames、MutationObserver、innerHTML、clientWidth、clientHeight、createElement、appendChild、removeChild、setAttribute、removeAttribute、elementFromPoint 和活 CSSOM。排除通用浏览器导航环境、脚本 VM 及另一套 DOM。

## Electron Lite

Electron 是桌面行为参照。以下是候选范围，当前桌面命令均不能仅凭同名认定等价。上游链接用于定位，进入实现前逐成员冻结 Electron 发布版本、平台和对照记录。没有等价行为就明确拒绝或保留原生语义。

| 优先级与参照 | 目标子集 | 差距与验收 |
|---|---|---|
| 首批 [app](https://www.electronjs.org/docs/latest/api/app) | isReady、whenReady、quit、窗口全部关闭通知 | 区分应用就绪、文档挂载和首次可显示。验证退出取消、最后窗口关闭和平台差异 |
| 首批 [BrowserWindow](https://www.electronjs.org/docs/latest/api/browser-window) 与 [BaseWindow](https://www.electronjs.org/docs/latest/api/base-window) | 创建、标题、显示隐藏、焦点、最小化、最大化、恢复、尺寸约束、全屏、close、closed、isDestroyed | 仅应用就绪后创建。窗口装载 Ruvue 内容，明确无 webContents。请求、实际状态、事件分开。全屏完成以平台事件为准 |
| 首批 [screen](https://www.electronjs.org/docs/latest/api/screen) | 主显示器、全部显示器、Display 的 id、bounds、workArea、scaleFactor | 现有物理坐标按目标显示器转换，不能简单全局除 DPR。覆盖负原点、跨屏混合 DPI、热插拔及舍入 |
| 候选 nativeTheme、dialog | 深浅色及变更、父窗口关联的选择界面 | 仅显示与返回选择结果，取消与系统失败分开。不增加文件访问能力 |
| Windows | Menu、Tray | 单层弹出菜单、窗口持有的托盘图标、提示和点击 |
| 只读 | nativeTheme | 已观测的窗口深色偏好 |
| 暂缓 | Notification、NativeImage、应用菜单栏 | 不提供后台服务 |

### 生命周期与同步取消

`App` 和 `BrowserWindow` 通过 `on`、`once` 注册类型化回调，`off` 按事件与注册返回的 `ListenerId` 移除。每个对象最多 128 项，按注册顺序同步派发，派发中解绑从下一次起生效。一次性监听器在进入回调前移除。回调须满足 Send + Sync，不能阻塞，线程取决于触发方。通知不重放；应用已就绪时 `when_ready` 内联执行。

- 首次成功呈现后依次派发 `AppLifecycle::Ready`、已排队的 `when_ready` 回调、首窗 `WindowLifecycle::ReadyToShow`。这是 Lite 的应用就绪时点。其他窗口各自在首次呈现后通知一次。Windows 子窗可设 `show: false` 隐藏首绘并在回调中调用 `show()`。隐藏模态窗和未适配平台明确拒绝。
- `close()` 及原生关闭请求先同步派发 `WindowLifecycle::Close`。调用 `prevent_default()` 取消本次请求及正在进行的应用退出。未取消时才进入原生延迟确认机制。强制 `destroy()` 跳过取消。窗口身份注销后派发 `Closed`。
- `app.quit()` 先同步派发可取消的 `AppLifecycle::BeforeQuit`，再按创建逆序逐窗请求关闭。任何窗口否决会停止剩余步骤，已关闭的窗口不恢复。
- 主动退出略过 `WindowAllClosed`，自然关闭最后一窗会通知它。随后依次通知 `WillQuit`、`Quit`。Lite 当前不维持零窗口循环，最后两个阶段仅供观察，不能用 `WillQuit` 阻止退出。事件队列供原生观察，不能追溯取消。

```rust,ignore
use ruvue::electron::{AppLifecycle, BrowserWindow, BrowserWindowOptions, WindowLifecycle};
let child = BrowserWindow::new(&parent, BrowserWindowOptions {
    show: false,
    ..Default::default()
})?;
let handle = child.clone();
child.once(WindowLifecycle::ReadyToShow, move |_| { let _ = handle.show(); })?;
let token = app.on(AppLifecycle::BeforeQuit, move |event| {
    if unsaved.load(std::sync::atomic::Ordering::Acquire) { event.prevent_default(); }
})?;
app.off(AppLifecycle::BeforeQuit, token)?;
```

窗口命令中的 decorations、monitor、drag、redraw、updateInterval 按原生语义单独评估。post_window 等受限消息保留宿主权限边界，不仿制进程 IPC。仅评估 WebContents 的焦点编辑命令子集。排除 Node、Chromium、完整 WebContents、preload、session、DevTools、remote 及 JS 进程模型。

## 归属与迁移顺序

遵守[模块所有权](ownership.zh-CN.md)。ruvue 只选择标准公开路径，直接导出唯一定义。ruvue-web 保持纯规则和数据，不依赖 runtime。ruvue-runtime 持有挂载句柄、监听生命周期、队列与桌面服务。ruvue-view 只传递已有视图协议。ruvue-parser、ruvue-css、ruvue-compiler 分别负责源语法、样式规则与类型化生成。ruvue-build 和 ruvue-backend-ruvis 负责交付及宿主装配。CLI 从同一契约查询。无需新增 Electron crate、二次包装、镜像数据结构或 Worker。生成端不得反向依赖应用门面。

### 标准适配与数据所有权

- **Ruvue 适配标准。** Web、Electron、CSS 的术语、对象身份、权限、事件、错误、时序及语义差异由 Ruvue 负责。多个入口复用同一份原生资源。标准要求不能直接变成对 Ruvis 的接口设计要求。
- **Ruvis 自主实现。** 按自身渲染、布局、编辑和平台需要定义原生接口。图形、字形及像素处理优先委托 Skia，桌面焦点与窗口等交给合适的平台能力。已有能力不足时只提交原生需求和证据，由 Ruvis 自行决定是否及如何实现，不要求提供 Web IDL 或 Electron 对象。
- **全链路尽可能零复制。** 同步只读优先借用，独占数据优先移交所有权，跨帧不可变数据优先使用已有共享句柄。避免为接口改名重建树、复制命令或经 JSON 往返。选区读取只处理所需范围，字体字节尽量直接移交解码方。共享字体数据不能共享文档注册状态。禁止为了少一次复制延长无效借用或破坏可观察的快照隔离。
- **验收独立计量。** M0 记录数据源、所有者、释放点和现有复制次数。M1–M5 按同场景核对 Ruvue、Ruvis、Skia 边界的实际复制次数、字节数、峰值内存和耗时。区分句柄克隆、所有权移动、整块复制和格式转换。后端内部无法观测的部分标未测。必要复制注明原因并验证隔离与释放，新增无依据的全量复制阻塞合入。性能证据不与标准断言匹配度混算。

### 分阶段迁移计划

决策基线为 `9adfa763`。以下编号表示待实施工作，不代表已公开能力。P0 阻塞入口切换，P1 为冻结解除后的首批功能，P2 单独立项。先按依赖完成已有能力迁移，禁止把新增行为混入改名提交。

| 阶段 | 优先级与依赖 | 实施范围 | 通过条件 |
|---|---|---|---|
| M0 契约基线 | P0，起点 | CLI 和契约负责人逐项核对[盘点](api-inventory.zh-CN.md)，记录标准名、唯一 Rust 路径、对象、参数、返回、错误、单位、时序、平台和证据。固定 Web 规范快照与 Electron 参照版本 | 278 个查询键逐项有去向，含 274 个 partial 和 4 个 native。14 个宿主操作、17 个任务、16 个窗口命令、76 个事件分别核对。无遗漏、无同名冲突，不把原生扩展升级为标准能力 |
| M1 Web 挂载与事件 | P0，M0 后 | runtime、编译器和门面同时迁移 `web::Document`、`Element`、`Window`、查询、引用、焦点及监听器。修正按 Element 末段名称识别的生成逻辑 | 两条交付路径验证同名业务类型、限定路径、无匹配与语法错误、同步取消、捕获与解绑。重挂载后旧句柄失效，双窗口互不串用文档 |
| M2 Web 其余现有能力 | P0，M1 后 | 分批迁移几何、滚动、选区、控件、样式、计时、观察、动画、Canvas 与性能接口。优先映射表单选区与替换，隔离底层资源操作 | 对照迁移前的坐标、帧序、选区、回调、像素及错误。快照和异步队列继续标 partial。原有查询键的能力变化均有解释和证据 |
| M3 Electron 桌面核心 | P0，M1 后可准备宿主测试，M2 后切换 | 先确定 `App` 就绪和 `BrowserWindow` 身份，再迁移标题、显示、焦点、尺寸、关闭，最后处理 `Screen`、`Display` 与 DPI。桌面命令枚举留内部 | 原生双窗口验证就绪顺序、关闭取消与重试、closed 仅一次、销毁后错误。混合 DPI、负原点、跨屏及热插拔与固定 Electron 行为记录对照。队列接受不能冒充执行完成 |
| M4 双入口封版 | P0，M2 和 M3 后 | 统一检查导出、CLI、补全、文档、生成宿主及仓库内示例。清除已迁移的旧路径与过期夹具 | RVUI 与静态交付均通过。旧路径和 camelCase 方法别名编译失败。CSS、HTML、Vue 和事件字符串保持原文。既有用例无遗漏，P0、P1 缺陷清零 |
| M5 字体 | P1，M4 后且专项解冻 | 按 F0–F5 实施 `web::FontFace`、`web::FontFaceSet` 与 CSS 字体加载。F0 可在 M0 后提前只读核对 | 正文实际命中、加载时序、文档隔离、资源回收和视觉证据全部具备后才登记相应子集 |
| M6 桌面展示 | P2，按场景另行批准 | 仅评估主题、菜单、托盘及对话框的最小展示子集 | 测试界面生命周期、交互与释放，业务操作由应用回调执行 |

**标准能力优先。** M0 先排除非展示能力，再将范围内同类原生能力按对象、焦点、权限、参数、返回、时序、事件和错误逐项对照。M2 优先复用 Web 标准成员或其组合，M3 对仍缺失的桌面命令优先采用 Electron 语义。两者均不能表达的独有能力才保留原生扩展。不得因旧命名不同而重复造接口。详见[编辑能力与单项匹配度](api-inventory.zh-CN.md)。M4 按模块出具逐成员报告，缺少必测结果不得封版。

**每批切换规则。** 同一变更同时修改唯一定义、导出、生成调用、机器登记、示例与正反例。只移除已有等价去向的旧实现。缺少等价行为的成员保留独立原生能力或明确列为未支持，不能通过删测试解决。发生回退时撤回该批变更，不增加兼容层。

**验收位置。** M0 核对 `ruvue api --json`、`ruvue capabilities --json`、CLI 测试和 `tools/web-contract.py`。M1–M2 使用 `tools/host-listeners.py`、`tools/web-seal.py` 及适用的固定 WPT 行为用例。M3 使用 `tools/host-api-windows.py` 和按平台采集的桌面事件序列。M4 汇总既有完整自动化、原生宿主和文档检查。按提交记录已跑、跳过、环境限制及新增反例。未运行的平台不得标为通过。

### 字体 API 实施顺序

[现有样式后端](../../crates/ruvue-backend-ruvis/src/style.rs) 处理 font-family。当前固定 Ruvis 快照的 [Scene::register_web_font](../../vendor/ruvis/crates/ruvis/src/ui/text.rs) 限 wasm32。[DocumentFonts::register](../../vendor/ruvis/crates/ruvis/src/ui/authoring/document.rs) 属于文档排版对象。Canvas 和 Drawing 也有各自的注册入口。上述事实不能证明桌面 Ruvue 正文使用同一个字体上下文。

1. **F0 验证桌面排版路径。** 从模板正文追踪到度量、换行和绘制。使用许可允许随库分发的字体字节与唯一族名，验证未安装该字体的机器也能命中。若现有能力不能作用于正文，先记录所缺的最小原生注册、失效或释放能力，另行评审 Ruvis 变更。此时停止对外发布字体接口，不用系统安装或 Canvas 绕过。
2. **F1 建立文档级资源生命周期。** 先验证字节所有权、解码失败、同名不同字节、重复加载、文档销毁和重挂载。只共享可安全复用的不可变资源。注册、匹配及失效归所属文档，避免全局污染。
3. **F2 接通 Rust 字体对象。** 先支持 FontFace 字节来源、status、load 和完成结果，再提供同一文档稳定的 `document.fonts()` 及手动条目的 add、has、delete、clear。覆盖坏数据、重复调用和卸载时在途结果。未完成时序验收前不公开半套接口。
4. **F3 接入 CSS。** 优先随包资源的 `@font-face`、src、font-family、font-weight、font-style 和回退。两条交付路径使用相同字节及匹配规则。验证粗细、斜体、缺字、重排与样式表移除。手动删除不能破坏 CSS 连接条目。
5. **F4 完成集合时序。** 实现 FontFaceSet 的 load、check、status、ready 与 loading、loadingdone、loadingerror。覆盖无匹配、部分失败、并发请求和第二轮加载。ready 等必要布局完成，不能作为字体命中证明。用事件序列与布局结果验证，不按固定延时判断。
6. **F5 封版。** 运行库内 Rust 示例、适用的字体行为用例和 CSS 像素对照。Chrome、RVUI、静态交付显式指定同一字体文件和族名，记录文件摘要、字形回退、字号、DPI 与平台。对照度量、换行和像素，并用缺字反例证明能检出回退。记录冷加载、重复加载耗时、内存和字节复制次数。网络字体、系统枚举与未验证格式继续排除。

本轮仅制定计划。各阶段通过后才更新实际能力登记。

## 系统平台特性的适配规则

公共 Rust 签名跨目标保持一致。平台判断按成员及参数组合执行。纯数据构造和校验不依赖桌面环境，例如构建 Menu 模板。弹出菜单和注册托盘要分别判定，不能由一项成功推断另一项可用。

- Ruvis 负责目标平台后端、当前窗口系统与会话能力探测、资源释放和原生回执。优先使用已有跨平台窗口机制，只为差异部分实现平台驱动。
- Ruvue 负责标准语义、限制和诊断。目标平台或宿主未适配时在入队前返回 `Unsupported`，不建立待完成状态。已适配而宿主尚未就绪使用 `NotReady`，观测值暂缺使用 `Unavailable`。已入队操作失败沿用对应失败事件。禁止静默成功、虚构默认值或自动启动后台服务。
- 新适配应在现有 Lite 成员契约标明目标、后端条件、所需宿主能力、参数限制与验证状态。CLI 面向指定构建目标查询静态支持范围，运行时以实际宿主为准。交叉编译不能使用构建机环境推断目标能力。
- 每个适配需覆盖已支持、未适配、宿主未就绪、系统拒绝及销毁清理。编译通过仅证明可构建。平台行为验证通过后再标注实测范围。

当前 Windows 弹出菜单和托盘有原生实现，其他平台未适配。主题读取沿用窗口观测，能否取得值取决于后端。后续逐项扩展，不整个平台一次性宣称支持。

平台适配的唯一入口是 Ruvis 的统一原生接口。Ruvue 消费其能力与结果，映射为标准术语和错误，不按操作系统分派，不直接调用平台 SDK。应用可用相同代码调用同一成员。宿主从 Ruvis desktop-capabilities 1 获取能力，子窗继承同一驱动。弹出菜单、托盘、外框设置、全局光标和工作区分别判定。右键事件触发时机和检查器本地管道也由 Ruvis 选择。

### 平台边界审计

| 领域 | 差异归属 | Ruvue 使用方式 |
| --- | --- | --- |
| 菜单、托盘、外框、光标、工作区 | Ruvis desktop 驱动 | 分项读取能力，缺失时返回 Unsupported。菜单模板构造不依赖平台 |
| 窗口父子关系与模态 | Ruvis 桌面事件循环及原生窗口后端 | 逻辑所有权、输入阻断及级联关闭跨平台。Windows 额外设置原生所有者和禁用状态，不承诺其他平台的系统层级 |
| 输入、剪贴板、选择文件、辅助功能 | Ruvis 输入、设备及系统驱动 | 依照驱动指定的次键触发阶段派发事件，保留文件路径原生编码和系统失败回执 |
| 字体、文本、主题、显示、GPU | Ruvis UI、Skia 和原生窗口后端 | 消费观测及渲染器能力，硬件模式需要帧级证明。CSS 参考样式由 Ruvue 定义 |
| 检查器 | Ruvis 本机凭据通道 | 仅调试宿主显式启用，不支持时不启动监听 |

构建目标、MSVC 链接、ICU 文件部署、缓存安全检查、测试数据及平台专机验收属于工具链。它们不参与应用桌面行为分派。平台名称仅作环境信息，不能代替能力判定。

### BrowserWindow 平台支持

参照 [Electron BaseWindow](https://www.electronjs.org/docs/latest/api/base-window) 和 [winit 0.30.13](https://docs.rs/winit/0.30.13/winit/window/struct.Window.html)。下表以外的平台返回 `Unsupported`。已接入驱动但缺少观测时返回 `Unavailable`。命令成功仅说明已提交。读取以最近一次系统观测为准，调用 `query_snapshot` 可以请求刷新。

| 成员 | 驱动 | Lite 范围 |
| --- | --- | --- |
| getTitle、isResizable | Windows、macOS | 标题和调整大小策略。Linux 不用空字符串或最后命令充当读回 |
| setMinimumSize、setMaximumSize | Windows | 外框宽高各 1–16384 DIP，两个零清除单侧限制。保留另一侧，拒绝交叉限制。按 DPI 和窗口样式换算，客户区至少 1 物理像素，系统可进一步限制 |
| center | Windows | 当前显示器工作区居中，物理坐标向下取整 |
| setAlwaysOnTop、isAlwaysOnTop | Windows | 仅普通置顶布尔值，不接受层级，读回系统扩展样式 |
| setIcon、setSkipTaskbar | Windows | 仅单个 32×32 非预乘 RGBA8 图标和布尔任务栏开关，不接受文件路径 |
| setOpacity | 暂缓 | 需要独立验证原生合成及透明窗口 |
