# 展示 API 的标准归属与数据流审计

本轮实现更新。Ruvue 首批开放范围以 liteContract.allowedMembers 为准。原生字体变更已固定到 Ruvis 4fa7e9e，支持范围见[文档字体](../web-api.zh-CN.md)。下文为实现前的审计基线。

固定 Ruvue `85e3d5041a22bf1c16315e0c6f1917535c51b41d` 和 Ruvis `3b02d29cf0c031ddc13fd299b2c531d270d6070c` 的 standard-api。两者为独立工作树。Ruvue 的 [Cargo 依赖](../../crates/ruvue/Cargo.toml) 仍指向 vendor 的 Ruvis 0.2.6。两份 crates/ruvis/src 的 116 个 Rust 文件统一换行后逐路径内容相同，没有改依赖或主线。

本次只决定应当迁移什么。成员、状态和平台以[机器契约](api-contract.zh-CN.md)和[逐项盘点](api-inventory.zh-CN.md)为准。下文是固定提交的审计解释，不能作为新增授权。Ruvis 的原生实现与复现实验见该仓库 `docs/display-data-audit.zh-CN.md`。

## SA1 Web IDL Lite

[WebRef](https://github.com/w3c/webref) 的 `@webref/idl@3.88.3` 用作声明索引。对 384 个审计键按来源拆分为 Web 317、Electron 59、Ruvue 原生 7、Node 文件系统 1。键包括模块、接口、方法、属性、事件与行为缺口，不能计算全标准覆盖率。

1. Web 317 项中，307 项直接匹配声明接口或成员（含 document → Window.document）。另 4 项按真实控件拆分（两类媒体元素、两个 setRangeText），4 项为 NodeList 的 iterable，1 项为 FontFaceSet 的 setlike。继承和 mixin 按声明者查。总计 316 项能定位上游声明。余下 Window.getComputedStyle.live 是活值行为缺口，禁止生成同名属性。
2. 现有 278 个 CLI 键中，269 项属于范围内的 Web 部分能力，2 项 Clipboard 读写属于标准但排除，7 项为原生登记或旧分组。269 项按声明来源为 HTML 97、Geometry 90、DOM 44、CSSOM View 14、Performance Timeline 5、Web IDL 4、User Timing 4、Pointer Events 3、High Resolution Time 2、Intersection Observer 2、CSSOM、Resize Observer、Fullscreen、Web Animations 各 1。
3. 317 个 Web 键按审计状态为 269 部分、20 计划、13 不支持、11 范围外、2 暂缓、2 候选。现有 CLI 的 partial 不是行为通过率。268 个绑定可以提取 Rust 声明，10 个类型、序列化或切片映射不具有独立签名，只有 12 项提供原生调用参数校验。两个目标入口仍未发布。

| 归属 | 保留及迁移门槛 |
|---|---|
| [DOM](https://dom.spec.whatwg.org/)、[HTML](https://html.spec.whatwg.org/multipage/) | 区分 Node、ParentNode、EventTarget、HTMLElement、表单及 Canvas。查询无结果、非法选择器、节点重挂载及同名 id 分测。不能将通用 Element 上的 checked、getContext 等投射给所有接收者。保留声明式树所有权 |
| Web IDL、Geometry | DOMException 是基础类型。可写与只读几何共用 Rust 类型不代表相同写权限。矩阵运算、非有限输入、值快照和变换空间分别核验 |
| CSSOM、CSSOM View | computed_style 为快照，矩形读取不强制布局且存在变换前与可空差异。滚动使用一个 Rust 选项对象，接受后可能异步运行。隐藏、裁剪、缺几何和缩放分测 |
| Pointer Events、Fullscreen、观察器 | 捕获按指针生命周期。文档全屏与桌面全屏分开。布局观察以提交批次为准，不能将合并记录声明为完整队列 |
| HTML Canvas、Web Animations | 保留绘制状态、像素隔离、路径和资源身份。仅承诺已登记的动画子集，不把原生 motion 对象称为完整 Animation |
| Performance、时钟与中止 | 限 UI 帧、输入响应和界面诊断。按对象时钟、取消与卸载核验，不能据此导出通用后台作业系统 |
| 字体与媒体 | 文字排版和图片展示纳入。CSS Fonts 与 Font Loading 分别审核。video、audio 暂缓，应用自行提供帧或资源 |

**76 条事件记录单列。** 按 eventContract.events 的 17 种 interface 字段值核对。鼠标、键盘、焦点、滚轮、组合输入关联 UI Events，指针关联 Pointer Events，触摸关联 Touch Events，选区关联 Selection API。beforeinput、input 结合 Input Events 与 HTML 控件语义。拖放、提交、表单、弹层及加载关联 HTML，滚动和 resize 结合 CSSOM View，动画和过渡归属相应 CSS 模块。复制剪切粘贴只保留用户触发的编辑交互。fullscreenchange、fullscreenerror 属 Fullscreen。search 单独保留为待核验的非通用行为。Event 为基础载荷，不能反推事件来源。逐项的冒泡、可取消、默认动作和有效对象仍查[事件规范](../events-standard.zh-CN.md)，不把这 76 项加到成员数量。

### 从 Rust 反查清单外能力

对 `crates/ruvue-runtime/src/app/references.rs` 和同名子目录逐文件提取直接 `impl 类型名` 内 `pub fn`，按接收者与方法名去重。将 [Rust 声明快照](../../apps/cli/src/signatures.json) 的 Document 路径和点号转为同一键。此处不含宏展开、trait、泛型 impl 或重导出可见性证明。结果是待审计差集，不是新增接口数量。

| 接收者 | 直接方法 | 未直接对应签名键 | 归属与决定 |
|---|---:|---:|---|
| Document | 9 | 0 | 仍须验证空值、时序与身份 |
| WebElement | 92 | 26 | 14 个同名 native 操作已在 SA3 覆盖。余下 12 个按下文分流 |
| WebWindow | 20 | 3 | mark_with_detail 对应 User Timing mark 的参数分支。environment 是宿主快照，take_animation_frame 是帧消费机制，不新增标准名 |
| CanvasRenderingContext2D | 82 | 2 | fill_with_rule、clip_with_rule 属 HTML CanvasDrawPath 重载候选。核对填充规则与路径组合后归并 |

- [CSSOM View 与表单](../../crates/ruvue-runtime/src/app/references/dom.rs) 的 client_width、client_height 已返回 Option<u32>，[生成分派](../../crates/ruvue-backend-ruvis/src/emit/web.inc)与[渲染器](../../crates/ruvue-backend-ruvis/src/renderer.rs)有读取路径。CLI 的 unsupported 是标准未开放，不能推导原生未实现。先测内边距、滚动条、无盒、根节点、取整、失效后读取。set_scroll_left、set_scroll_top、set_value 已有写入口，必须另验只读、选区、事件和长度限制，读取许可不传递到写入。aria_value_now、set_aria_value_now 归 WAI-ARIA 的 ARIAMixin 候选，当前写入需核实旋钮编辑器限制。
- [观察与动画](../../crates/ruvue-runtime/src/app/references/effects.rs) 的 observe_intersection 已接收 root、thresholds 和 margin。ObservationKind 还存在 BorderBox、DevicePixelContentBox、ChildList、Subtree。[宿主](../../crates/ruvue-backend-ruvis/src/emit/web_effects.inc)有相应采样。合并后的子树快照没有证明 MutationObserver 的逐条记录与投递时序，继续拒绝标准调用。animate_with_options 与 WebAnimation 的 play、pause、finish、cancel、current_time、play_state 先按 Web Animations 复用并核对时间、取消和重入，不承诺完整时间线。
- scroll_to_key、scroll_to_index 是原生虚拟列表定位，submit_canvas 是批量提交，三者留原生。以上 7 + 2 + 3 项与 14 个 native 方法合计 26。
- 附属对象同样需要按行为核对。DomTokenList 和 HtmlCollection 的集合访问归 DOM，MediaQueryList 的 media、matches 归 CSSOM View，PerformanceObserver 的 observe、take_records 归 Performance Timeline。Subscription::drain 为异步观察，不是同步监听。ImageData、CanvasBlob、ImageFormat 仅按标准允许的像素或导出行为评估。ListenerDocument、LayoutSubscription、Registration、CanvasBatch、Host 服务及内部辅助函数不因 Rust 可见就自动纳入标准面。

**迁移门槛。** 后续每批同时做查询键到声明和声明到查询键的双向差集，要求每个差异注明归并、保留原生、排除或待验证。先测再登记，尤其不把观察枚举、自定义根、动画控制或属性 setter 自动变成调用许可。原 278 项与上表不能相加。

## SA2 Electron Lite

按 [Electron v45.8.3](https://github.com/electron/electron/tree/v45.8.3/docs/api) 核对 19 个模块或结构文档。43 个计划键和 2 个焦点编辑候选能在对应成员或事件条目定位。另有 5 个暂缓和 9 个范围外键。核对的是名称和语义边界，没有执行 Electron 对照程序。Electron 不属于 Web IDL。

| 模块与数量 | 本地来源和缺口 | 准入条件 |
|---|---|---|
| app 4 | ready、首次显示和全部窗口关闭是不同状态，现有单窗口就绪不能证明应用生命周期 | 只开放 UI 就绪与退出流程。验证取消和最后窗口策略，不开放进程管理 |
| BrowserWindow 2、BaseWindow 26 | [WindowLease、OpenWindow 和快照](../../crates/ruvue-runtime/src/app/windows.rs) 绑定同入口、独立 Worker。现有快照缺少标题和 resizable 的直接读取。ready-to-show 不等于 ChildReady | 真实显示前帧、跨窗口隔离、销毁后拒绝、事件顺序。禁止用最近写入冒充系统查询 |
| screen 5、Display 4 | Monitor 是物理像素快照，含 scale、primary、可选名称，未提供稳定 Display.id 和 workArea | 实测负原点与跨屏混合 DPI、工作区、热插拔与指标变化。不能从屏幕大小猜工作区 |
| nativeTheme 2 | dark 可能缺失 | 只做外观与更新事件。无平台证据时不声明 |
| webContents 2 候选 | 仅评估焦点插入和撤销。当前 Rust 按元素及焦点判定，布尔返回与异步完成不同 | 不创建 WebContents，不引入 Chromium。若只需替换选区优先用 HTML |
| 暂缓及排除 | 托盘、菜单、通知、NativeImage、选择界面暂缓。完整 webContents、IPC、网络、Shell、会话、全局快捷键和独立剪贴板服务排除 | 只有用户可见且有明确生命周期的交互才可另立需求。文件内容和业务处理交给应用 |

**16 条窗口命令逐项处置。** [生成宿主](../../crates/ruvue-backend-ruvis/src/emit/desktop.inc) 直接转交 title、visible、focus、minimize、maximize、fullscreen、resizable，均须区分入队和已生效。restore 连发取消最小化和取消最大化，不能直接当作上游 restore。resize、limits、monitor 先核对内外尺寸、单位和显示器身份。close 直达 proxy.close，可能绕过 guard。应使用[桌面事件](../../crates/ruvue-backend-ruvis/src/emit/desktop_events.inc)的请求与决定机制验证关闭取消，不把直关映射成可取消关闭。decorations、drag、redraw、updateInterval 留宿主展示机制，不能映射成任意定时器或跨应用控制。

## SA3 仅保留展示和必要交互

先问能力是否必需，再比较标准语义。对外只保留一个确切去向，不增加别名。以下为后续处置建议，未删除已有实现。

| 现有能力 | 去向 |
|---|---|
| nativeHost.native 共 14 项 | copy、cut、paste 归焦点编辑。listen 归输入与事件。motion、next_frame 与动画和帧时序核验。paint、draw、pick、collection、measure、announce 仅作为绘制、命中、虚拟列表、度量与无障碍所需能力。profile、report 留诊断 |
| rustTasks 共 17 项 | click、dispatch_event、listen_document 归 DOM。after_frame、on_web_ready、watch_host 服务界面生命周期。after、every、debounce、throttle、cancel、pending、set_timeout_action 仅用于 UI 调度。on_notify、after_action 仅保留 UI 协调。latest、ordered 必须拆分界面回传和实际任务执行，见下行 |
| 7 个原生键 | selectedText 先复用 value 和 UTF-16 选区，保留密码保护和预编辑边界。insertText、undo 按上表候选处理。overlayGeometry、selectedOverlayCandidate 留浮层诊断。takeWebError、watchHost 留错误和观测通道 |
| [通用任务](../../crates/ruvue-runtime/src/tasks.rs)与[原生执行](../../crates/ruvue-runtime/src/native.rs) | latest、ordered 接受任意 job，创建 ruvue-task 线程。清单之外，NativePort::spawn 与 block_on 经 [runtime](../../crates/ruvue-runtime/src/lib.rs) 和 [ruvue](../../crates/ruvue/src/lib.rs) 重导出，可运行任意闭包或 Future。禁止纳入 Lite。迁移前先核对生成宿主依赖，把通用执行交给应用，仅保留界面取消、顺序回传、唤醒和资源句柄，保留取消、乱序、卸载及关闭测试 |
| 输入、图形和扩展导出 | 挂载快捷键、手势、触摸、拖放不等于全局监听。Drawing、Surface、GPU、虚拟网格、图片解码和框架启动留原生。根层 ruvis、runtime、serde 重导出不自动进入 Lite |
| [图片加载](../../crates/ruvue-runtime/src/images.rs) | 已有可选 network-images 通过 reqwest、tokio 处理网络和缓存。默认关闭不等于已移除。后续先保留应用注入和取消测试，再移出框架网络传输。打包与开发工具的工程读取不属于运行时文件 API |
| [通用文字剪贴板](../../crates/ruvue-runtime/src/app.rs)、[文件剪贴板](../../crates/ruvue-runtime/src/app/file_clipboard.rs) | 现有 Host 支持票据和路径队列。禁止提升为 Lite 的通用服务，迁移时拆开控件交互与任意读写。独立应用需求交由 Rust 库 |
| post_window、原生宿主通信 | 只保留窗口身份、父子关系和界面所需消息。现有受限通信不是通用 IPC，禁止添加文件、网络、任意执行通道 |

## SA6 从应用到呈现

| 环节 | 所有权与复制审计 | 优先级 |
|---|---|---|
| Document、事件、状态 | [引用](../../crates/ruvue-runtime/src/app/references.rs)复用 Host 与实例，查询字符串转成拥有的 String，查询结果和集合有快照成本。[传输](../../crates/ruvue-runtime/src/app/references/transport.rs)按请求移动操作，队列与返回值跨生命周期。模板、逻辑树和已提交布局不可互相充当同步结果 | P0 保持身份与卸载安全。不要为入口重建树或复制事件历史 |
| NativePort::spawn | 在 ruvue-native 线程完成后以 Value 构造包含 id 和结果的数组，再分配 JSON 字符串投递 Completion。超过 1 MiB 时重新生成错误消息。不同于 Tasks 泛型结果回传 | P1 不让图形、字体等大对象经此路径。后续随通用任务迁移消除多余序列化，保留关闭时的释放与通知检查 |
| [原生投影](../../crates/ruvue-runtime/src/native_view.rs)、[列表](../../crates/ruvue-runtime/src/native_view/lists.rs) | Plan 快照构造可克隆计划再以 Rc 共享。project_rows 收集父行 Arc、保留旧表并构造下一张表。稳定 splice 可移动已有单元，密集或结构变化不保证只访问变化行。属性与局部变量有 to_vec，字符串投影存在 clone | P1 按局部、重排、密集三种负载分别计量，不把移动句柄计成深复制 |
| [事件投影](../../crates/ruvue-backend-ruvis/src/emit/standard.inc) | 组合输入、选值和文本提交可克隆文本，滚动观察可复制返回值集合 | P1 优先核对借用期限，不能让异步通知借用已释放的事件体 |
| [Surface](../../crates/ruvue-runtime/src/surface/bitmap.rs) | Vec 进入单槽，reader 取出一次，[宿主](../../crates/ruvue-backend-ruvis/src/emit/surface_bitmap.inc)交给 SurfaceBitmap::rgba8。后续复用准备好的句柄。Ruvis 预乘有分块回写，1920×1080 合计 8,294,400 字节 | P1 若应用本来持有预乘帧，先证明来源、行跨度、格式和释放，再评估跳过转换 |
| [Canvas](../../crates/ruvue-runtime/src/app/references/canvas.rs) | put_image_data 消费 ImageData，[绘制分派](../../crates/ruvue-backend-ruvis/src/emit/worker_art.inc)借用字节写画布。get_image_data 必须分配独立可变结果。批量命令有单次移动测试，不能据此宣称后续栅格化零复制 | P1 保留快照隔离。避免只为参数验证重编码像素 |
| [Drawing](../../crates/ruvue-runtime/src/graphics.rs)、图片 | 相机复用 Arc 几何，修改共享 shapes 可能触发写时复制。自定义加载器返回 Vec，decode 借用输入，解码像素另计 | P1 分开量化首次解码、句柄复用和旧帧存活时的复制 |
| 字体与样式 | 生成代码中 run_styles.inc 复制族名，run_typography.inc 复制特性与变体数组。重复注册字体可能重新解码和重建 provider | P0 先证明正文可见性与所有权，再优化元数据。字体文件与小型样式数组分账 |

Ruvis 既有 CPU 计数器在 1920×1080 稳态局部、双角、全图三组分别观察到每帧 1,024、2,048、8,294,400 字节行复制，均未新增快照。此为 Canvas 到 Scene 的特定边界，不能推广为整链路数据。GPU、驱动、外部应用、峰值内存和 Worker 全量成本均未测。

## SA7 字体优先级与停线条件

1. **先解决正文入口。** 同一 [CSS 后端](../../crates/ruvue-backend-ruvis/src/style.rs) 下，临时最小组件 `div{font-family:"SA7"}` 通过 context，前置 `@font-face{font-family:"SA7";src:url("sa7.ttf");}` 报 RV9001。指定族名不代表支持注册字体。桌面 Scene 没有找到可接入的内存字体注册入口，register_web_font 限 wasm32。authoring 为独立可选的排版系统。
2. **验证作用域与成本。** Ruvis 探针在同一字号下，Canvas 注册前宽度 279.90234，注册后与 Drawing 同为 289.85938。另建正文 Scene 的宽度和像素校验均未改变。不能将两次独立注册当作全局共享。该探针向两个上下文各复制一次原始字体，合计 1,759,416 字节。不能由宽度独自证明每个字形命中。先向 Ruvis 提交字体资源注入、隔离回收与变更通知需求，原生设计归 Ruvis。禁止在 Ruvue 创建第二套字体排版树。
3. **再接 Ruvue。** [运行宿主](../../crates/ruvue-backend-ruvis/src/emit/runtime.inc)向正文和编辑器传递样式，Canvas 单独解析字体。先验证同一应用资源用于正文、编辑器、Canvas 和 Drawing，测试同名异字节、失败回滚、替换、撤销与跨窗口隔离。再按 [CSS Fonts 3](https://www.w3.org/TR/css-fonts-3/) 和 [CSS Font Loading 3](https://www.w3.org/TR/css-font-loading-3/) 接入本地字节、CSS 连接集合、load、check、ready、事件。缺字回退须有独立字形与像素证据。禁止自动文件或网络取数。

## 复验与决策

固定版本的 `ruvue api --json`、`ruvue api native --json` 与 `tools/api_lite_report.py --check` 分别核对原始键、签名与范围。按模块复核时读取 WebRef 对应 IDL 和 Electron 固定标签 docs/api 下的声明，名称核对不代替行为测试。

Ruvue 本机执行 `cargo test --locked --offline -p ruvue-runtime --lib --test event_target --test web_members --test web_geometry --test resource_teardown --test standard_events -p ruvue-web`，200 通过、5 个计时用例忽略。`cargo test --locked --offline -p ruvue-cli --test signatures` 另 3 项通过。无桌面整体验收、真实输入法或第三方业务应用验证。

建议先做 SA8–SA13 中不依赖新能力的入口和身份迁移，独立推进 SA14 的正文接入验证。未补齐原生前置条件时冻结文档字体、显示器缺失字段和关闭语义的发布。现有缺口是后续实施前置条件，不因本轮审计结束而视为已修复。
