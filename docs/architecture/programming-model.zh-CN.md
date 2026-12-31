# Ruvue 整体编程模型

**架构决策已确定，公开路径尚未迁移。** 基线为 standard-api 的 bfb7b926。当前使用方法见[挂载 API](../web-api.zh-CN.md)和[原生宿主](../guide/native-host.zh-CN.md)，现状与迁移范围见[逐项盘点](api-inventory.zh-CN.md)。本决策不解除功能冻结。

## 两个标准入口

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

fn minimize(window: &electron::BrowserWindow) -> Result<(), electron::Error> {
    window.minimize()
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
| `app.whenReady()`、`screen.getPrimaryDisplay()` | `app.when_ready()`、`screen.get_primary_display()` | 保留对象边界，等待结果按契约使用 .await |
| `nativeTheme`、`backgroundColor` | `native_theme`、`background_color` | Rust 对象变量和选项字段分词，外部协议键照原样传输 |

普通值使用字段，关键字用 `r#type` 等原始标识符。重载、缩写或属性写入出现同名冲突时先审定参数类型及语义，不能自动合并不同操作。尚未解决的项保持未开放。迁移不提供 camelCase 别名、旧路径转发或重复的 getter。

**语法和字符串保持原样。** CSS 使用 `@font-face`、`font-family`、`--brandColor` 和 `:focus-visible`，HTML 使用 `tabindex`，Vue 使用 `v-model`、`:class`、`@click.stop`。只对 Rust 标识符分词。例如 CSSOM 的 `setProperty` 在 Rust 中写作 `set_property("font-family", value)`。事件字符串 `DOMContentLoaded`、`ready-to-show` 和协议枚举字符串不参与转换。

验收按标准名核对上游语义，按 Rust 名核对公开声明、CLI 示例、补全与编译。两种名称指向同一份成员记录。负例覆盖旧路径、别名、错误缩写和错误事件字符串，分别验证编译失败或实际行为。不得为保留旧拼写关闭 Rust 命名检查。

## 当前实现与差距

[门面](../../crates/ruvue/src/lib.rs) 尚无两个目标模块。根层公开 app、events、graphics、surface、Handle、Context、图片加载与绘制函数，另外导出 ruvis、ruvue_runtime、serde 和 serde_json。prepared!、run!、app! 属启动与构建接口。迁移只为标准能力保留一个公开路径，生成代码依赖移入明确的实现边界。原生图形、图片与启动能力按实际用途保留。

| 当前来源 | 实际行为及风险 | 迁移决定 |
|---|---|---|
| [引用](../../crates/ruvue-runtime/src/app/references.rs) | `tasks.host().document()`、Document、WebElement、WebWindow 绑定 Host 和实例身份 | 公开 Document、Element、Window，复用原句柄。节点比较依据所属文档及实例，不凭 id 或样式相等 |
| [宿主](../../crates/ruvue-runtime/src/app.rs) | `Host::window(op)` 提交 Window 命令，NativeContext 的 window 访问宿主资源 | 命令类型留内部。窗口访问和文档视图分离，禁止把命令布尔值当成执行成功 |
| [监听器生成](../../crates/ruvue-compiler/src/rust/listener.rs) | 识别 WebElement 末段名称且生成固定 clone 路径，模板同步监听与订阅 drain 的时机不同 | 类型识别、生成路径和运行时派发一起切换。测试限定路径、同名业务类型、捕获和同步取消 |
| [桌面句柄](../../crates/ruvue-runtime/src/app/windows.rs) 与 [宿主生成](../../crates/ruvue-backend-ruvis/src/emit/desktop.inc) | WindowLease、WindowInfo、WindowSnapshot、Monitor、OpenWindow 按同入口和独立 Worker 管理。latest 快照、异步消息和受限父子关系不能直接满足 Electron | 保持单一资源所有者。基于窗口身份验证权限及关闭状态，禁止把快照当同步系统查询 |
| [CLI](../../apps/cli/src/web_api.rs) | 接口登记混合构造器、成员、观察扩展及原生操作。同步读取可能只取上次提交值 | 标准名、Rust 路径、可用性、数值单位、时序及验证证据分别登记 |
| [事件契约](../events-standard.zh-CN.md) | 事件清单含多个接口与宿主触发条件 | 事件字段、来源、传播与默认动作逐项验证，事件名存在不代表所有控件均能触发 |

宿主修订 10 下，Web 请求队列容量 256，接受期限 1000 ms，接受后仍可能等待 UI。桌面事件容量 128，须具备 desktop-events 能力。窗口数上限 64，消息上限 65536 字节。保留现有限制的诊断，不能将其解释为上游标准保证。锁内不调用用户回调，不能让等待 UI 的线程同时承担完成该请求所需的派发。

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
| 剪贴板与性能 | Web Clipboard 用文档权限、异步结果和拒绝语义。Performance 时间以所属上下文的单调时钟为准。系统服务和 Web 入口可共享底层资源，不共享权限假设 |

**字体作为下一项设计样例，尚未交付。** [CSS Fonts 3](https://www.w3.org/TR/css-fonts-3/) 负责声明、匹配、字重、样式与回退。[CSS Font Loading 3](https://www.w3.org/TR/css-font-loading-3/) 负责 FontFace、FontFaceSet 和加载事件。首批候选为显式本地字体字节、文档字体集合、load、check、ready、status、loading、loadingdone、loadingerror。CSS 连接的条目由样式表管理，手动注册条目由集合管理。共用字体资源不跨文档泄露注册。

check 判断给定文本是否还需要加载字体，不能证明指定字体存在或已实际命中。ready 等相关字体加载和必要布局结束，不保证全部成功。新加载周期重新取得完成信号，失败集合在 loadingdone 后报告 loadingerror。视觉验收另核对字体文件摘要、实际命中字形与回退。Ruvue 管理文档注册、匹配和失效，Ruvis 仅提供已有原生字体和绘制能力。网络、系统字体枚举、未验证格式与描述符保持未支持。

继续冻结现有未支持项，包括 dataset、getAttributeNames、MutationObserver、innerHTML、clientWidth、clientHeight、createElement、appendChild、removeChild、setAttribute、removeAttribute、elementFromPoint 和活 CSSOM。排除通用浏览器导航环境、脚本 VM 及另一套 DOM。

## Electron Lite

Electron 是桌面行为参照。以下是候选范围，当前桌面命令均不能仅凭同名认定等价。上游链接用于定位，进入实现前逐成员冻结 Electron 发布版本、平台和对照记录。没有等价行为就明确拒绝或保留原生语义。

| 优先级与参照 | 目标子集 | 差距与验收 |
|---|---|---|
| 首批 [app](https://www.electronjs.org/docs/latest/api/app) | isReady、whenReady、quit、窗口全部关闭通知 | 区分应用就绪、文档挂载和首次可显示。验证退出取消、最后窗口关闭和平台差异 |
| 首批 [BrowserWindow](https://www.electronjs.org/docs/latest/api/browser-window) 与 [BaseWindow](https://www.electronjs.org/docs/latest/api/base-window) | 创建、标题、显示隐藏、焦点、最小化、最大化、恢复、尺寸约束、全屏、close、closed、isDestroyed | 仅应用就绪后创建。窗口装载 Ruvue 内容，明确无 webContents。请求、实际状态、事件分开。全屏完成以平台事件为准 |
| 首批 [screen](https://www.electronjs.org/docs/latest/api/screen) | 主显示器、全部显示器、Display 的 id、bounds、workArea、scaleFactor | 现有物理坐标按目标显示器转换，不能简单全局除 DPR。覆盖负原点、跨屏混合 DPI、热插拔及舍入 |
| 后续 [nativeTheme](https://www.electronjs.org/docs/latest/api/native-theme)、[clipboard](https://www.electronjs.org/docs/latest/api/clipboard)、[dialog](https://www.electronjs.org/docs/latest/api/dialog) | 系统深浅色及变更、文本读写、父窗口关联的文件选择 | 可选深色快照不代表主题服务。异步票据不冒充同步 clipboard。取消选择与系统错误分开。平台能力缺失应诊断 |
| 暂缓 | Menu、Tray、Notification、Shell、GlobalShortcut、NativeImage | 挂载输入监听不能代替系统全局快捷键。未确定权限、所有权和平台证据前不导出 |

关闭路径必须先发出可取消 close，再按结果释放，最后一次性发出 closed。当前 request_close、guard_close、resolve_close 是协调机制，直接 close 可绕过守卫，不能直接映射 close 或 destroy。测试重复请求、取消后再关、父子窗口及关闭后调用。桌面事件按对象注册和移除，不走 DOM 捕获冒泡。保持 Rust 错误可判别，区分未就绪、已销毁、权限拒绝、平台不支持和队列拒绝。

窗口命令中的 decorations、monitor、drag、redraw、updateInterval 按原生语义单独评估。post_window 等受限消息保留宿主权限边界，不仿制进程 IPC。排除 Node、Chromium、WebContents、preload、session、DevTools、remote 及 JS 进程模型。

## 归属与迁移顺序

遵守[模块所有权](ownership.zh-CN.md)。ruvue 只选择标准公开路径，直接导出唯一定义。ruvue-web 保持纯规则和数据，不依赖 runtime。ruvue-runtime 持有挂载句柄、监听生命周期、队列与桌面服务。ruvue-view 只传递已有视图协议。ruvue-parser、ruvue-css、ruvue-compiler 分别负责源语法、样式规则与类型化生成。ruvue-build 和 ruvue-backend-ruvis 负责交付及宿主装配。CLI 从同一契约查询。无需新增 Electron crate、二次包装、镜像数据结构或 Worker。生成端不得反向依赖应用门面。

1. **冻结清单与缺口。** 以[现有契约](api-contract.zh-CN.md)和逐项盘点为起点，扩展同一 ruvue api 查询，按命名空间、接口、成员与签名定位。逐项核对标准全名与唯一 Rust 路径，先处理缩写、重载和读写冲突。记录依据版次、签名、支持级别、平台、单位、生命周期、错误、时序和测试证据。计划与已交付分离，缺证据不升级为 standard。
2. **统一 Web 入口。** 先处理 Document、Window、Element 和事件，再处理几何、控件、Canvas 与观察器。每批同时迁移定义、导出、模板生成、两条 Rust 交付路径、示例、CLI 和文档。删除旧公开路径，不加别名、转发方法或旧格式读取。编译失败用例证明旧路径和 camelCase 方法别名不存在。通过原始 CSS、HTML、Vue 夹具验证模板与字符串未被改写。
3. **统一桌面入口。** 按同一规则核对 Electron 方法、选项与事件原文。先校验应用就绪、窗口身份、关闭取消与坐标，再开放满足契约的成员。无法等价的能力留独立原生扩展。验证双窗口隔离、重挂载、跨屏和错误返回。桌面服务按平台逐项开放。
4. **专项解冻后再补缺口。** 字体优先。Web 用固定规范用例、适用 WPT 行为与像素参考，桌面用固定 Electron 版本的行为轨迹与真实系统测试。比较 RVUI 和静态交付，覆盖卸载、失败及取消，不引入另一套运行时。同步检查 tools/web-contract.py、tools/web-seal.py、tools/host-api-windows.py、CLI 测试与生成清单。保留原断言和覆盖，清除过期预期。

本轮只完成决策与审计。后续每批须以公开导出、查询结果、实际行为三者一致为完成条件。
