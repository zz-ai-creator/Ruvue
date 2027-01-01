# AP0–AP7 原生应用编程模型决策

Ruvue 721f84f9，Ruvis 2d6b4f7。本文冻结下一阶段设计，不声明新公共能力。双仓分别参考 Ruvis docs/ap-window-audit.zh-CN.md 和本仓 tools/ap-probe。

## AP0–AP1 窗口归属与目标成员

规范索引为 Electron [App](https://www.electronjs.org/docs/latest/api/app)、[BrowserWindow](https://www.electronjs.org/docs/latest/api/browser-window)、[Screen](https://www.electronjs.org/docs/latest/api/screen)。以下为候选范围，先冻结行为样本和 Electron 版次再登记 SA4。当前 electron 仅导出借用当前 Host 的 BrowserWindow，set_title(String) 与 set_full_screen(bool) 返回队列受理 bool。其余即使有底座也不得生成可用声明。Rust 按标准术语转 snake_case。

|成员或事件|参数、结果与限制|证据及顺序|
|---|---|---|
|App.isReady、whenReady、ready|无参，查询 bool 或等待就绪一次，主循环开始前拒绝建窗|新增应用级状态机，P0|
|quit、before-quit、will-quit、window-all-closed|quit() 请求退出，before-quit 和 will-quit 可取消。window-all-closed 不用于取消关闭且 quit 路径不保证触发|P0，不能用强制关闭替代|
|exit(code)、activate、getName、getVersion|退出码、平台激活、包元数据|P1，暂未承诺|
|BrowserWindow 创建|title 无 NUL，width/height 为正 DIP，x/y 有符号，parent 为存活句柄，modal 要求 parent，show/frame/resizable/transparent 分项验证|P0，当前 OpenWindow 仅 title、size、owned、modal、data。现有限制每边 16384、标题 16384 字节、data 65536 字节、64 个注册项|
|id、isDestroyed、fromId、getAllWindows、getFocusedWindow|稳定类型 ID、bool、可空句柄、句柄列表|P0，注册表不能长期持有视图状态|
|setTitle、getTitle、setFullScreen、isFullScreen|字符串或 bool，命令与观测分离|设置已有，标题回读和全屏完成事件待做|
|show、hide、focus、minimize、maximize、unmaximize、restore|无参请求，实际变化后发事件|Ruvis 有原语。blur、showInactive 和恢复语义待验证|
|isVisible、isFocused、isMinimized、isMaximized|无参，缺少观测须返回不可用|复用 WindowSnapshot，不能用 false 填空|
|get/setBounds、get/setContentBounds、get/setPosition、get/setSize|DIP 矩形、点或尺寸，无 animate|外框与客户区分开，现有物理快照不足，先补真实几何|
|setMinimumSize、setMaximumSize、setResizable|宽高、bool|Limits 仅约束客户区，拒绝反向上下限|
|getParentWindow、getChildWindows、setParentWindow|可空句柄、句柄列表、重设父级|创建时关系已有，运行时改父级暂缓|
|close、destroy、close、closed|无参，close 可取消，destroy 绕过守卫，closed 一次|复用 request_close、resolve_close、force_close，测试过期序号|
|ready-to-show、show/hide、focus/blur、resize/move、minimize/maximize/unmaximize/restore、enter/leave-full-screen|首个可展示帧和平台状态差异驱动|不可把 Opened 当作已呈现|
|Screen.getAllDisplays、getPrimaryDisplay、getDisplayMatching|显示器列表、主屏、矩形匹配|Monitor 序号只在当前快照有效，稳定身份、热插拔及跨 DPI 暂缺|
|center、setIcon、setAlwaysOnTop、setSkipTaskbar、setOpacity、setIgnoreMouseEvents|居中、图标、bool、透明度等|平台专项，未验证前拒绝|

Menu、Tray、原生 Dialog 延后逐项审计。拒绝 webContents、loadURL、任意文件装载、脚本、IPC 进程、网络和系统服务。mount/unmount、ViewHandle 属于原生扩展。初期维持 runtime 内部模块，独立契约成形后再评估拆库。

## AP2 移除窗口标签

明确移除 window 标签，不强制 main、div 或任意根元素。template 是编译期语法。空、文本、单元素、自定义组件和 Fragment 均合法。禁止生成额外布局盒。隐式 html、body 由宿主按文档提供，组件不创建文档。明确 body 默认样式、视口百分比、滚动根、焦点、继承、选择器和事件路径后再切换。

基线 rg -l '<window\b' 为 apps 29、crates 78、docs 21、editors 1、examples 72、tools 486，共 687 个文本命中文件，含测试和生成器，不等于 687 个应用。tools/ap-probe/roots.py 实测仅 window 通过。main、div、button 在后端根校验失败。多根、文本、空内容在 XML 解析失败。

迁移顺序：compiler/lib.rs 改为解析模板片段并保持源偏移，template.rs 解开单根组件替换，flow.rs 放开合规根控制流，多根属性透传须显式指定。backend 的 emit.rs catalog、document_boxes 当前依赖 window 且仅按样式插入文档盒，validate.rs 限制入口。将元数据迁入启动配置，resize 归 web::Window。随后迁移 RVUI、静态生成、监听热更、脚手架、IDE、示例和全部验收夹具。保留负例，删除旧入口。

## AP3–AP5 所有权与调度

应用持有注册表和共享服务，原生窗口持有可替换的挂载槽，挂载实例持有 Document、Worker、Scene 绑定、任务和订阅。复用 app/windows.rs 的 WindowLease，分开窗口 ID、Worker InstanceId、显示器序号和元素引用。替换先隔离准备，再切换代次，失败保留旧视图。卸载先封投递，再取消任务和订阅、撤回字体与表面、释放文档，最后销毁窗口。共享只读模板和资源句柄，禁止跨窗口借用元素或复制完整树。

emit/desktop.inc 的 Open 调用同一 make_window，需改为构建时登记多个视图工厂，按类型选择，复用静态宿主和 RVUI 装载逻辑。组件复用编译定义，挂载实例不共享。先保留 worker.rs 每根一个 Behavior，局部状态无需 Send 或 Clone。UI 不等待业务回调。现有 post_window 仅允许 opener 双向字符串，队列上限 128 并保留控制位置。迁移为绑定视图代次的有界类型化通道，满、关闭、过期分别报错。

普通字段仍走现有投影。应用、文档或窗口创建共享句柄，显式传入组件并复用 provide/inject。Struct 组织 Store。编译器记录字段到绑定的静态关系，运行时只登记共享依赖。写入递增版本，按目标合并待处理通知，释放锁后唤醒，Worker 读取最新值并局部投影。消费前清 pending，消费后复核版本以防丢失。卸载撤订阅。batch 仅合并通知。列表保留稳定键和结构差量，不按行强制分配 Signal。跨窗口命令用 Message，构造数据用 Props。暂缓线程池、Computed 和独立 reactive crate。

## AP6–AP7 可复现原型与基线

要求同级 Ruvis-standard-api 工作树，Windows 桌面。Ruvue 根目录执行以下命令。会显示并自动关闭两个窗口。

~~~powershell
cargo build --locked -p ruvue-cli
python tools/ap-probe/roots.py
cargo run --locked --manifest-path tools/ap-probe/Cargo.toml
cargo test --locked -p ruvue-runtime --lib app::windows
~~~

[原型](../../tools/ap-probe/src/main.rs) 只用 roxmltree 读取两个静态 .rv 模板外壳的文本，统计根数，手动绑定一个数值。两个真实 WindowSpec 和 Scene，各自具有独立 Worker，双首帧后共享值触发重绘，窗口 0 独占发送端，窗口 1 独占接收端，断言窗口序号及呈现后关闭，断言两次 Closed。空、纯文本、组件仅验证语法。未实现模板编译、完整 HTML 布局、组件装载、公开 Signal 或跨线程依赖自动发现。checkpoint 在测试中同步等待以隔离测量，严禁用于生产 UI。另测十个真实 Worker 的静态订阅表，不等同十个窗口或 OS 唤醒次数。

[Windows Debug 五轮原始记录](../../tools/ap-probe/baseline.txt)。各轮 500 次串行命令，以各轮中位值的中位数及 P95 的中位数报告。包含 submit 和 checkpoint，不含绘制。stats_alloc 记录进程 Rust 累计分配，非 RSS、峰值或 Skia 内存。

|路径|中位 µs|P95 µs|每次分配字节|
|---|---:|---:|---:|
|普通字段|18.4|29.5|581|
|共享原子值读取|16.6|28.2|583|
|有界消息|17.1|29.5|583|

每次 4 次分配。消息交替传递预分配 8 B 和 1 MiB Arc，接收端逐次比较地址，2500 次均无载荷换址，不推断整个绘制链零复制。1000 次连续写入后排空队列，中位 162 µs，仅 1、7 两个 Worker 各一次，关闭 1 后下一次只触发 7。旧实例投递被拒。双窗口从创建 Scene 前到两者首次呈现中位 143.399 ms，到关闭 167.671 ms，进程已预热。四个既有窗口测试通过，忽略单独的 release 路由基准。无生产改动，不据此判定性能达标。

下一步 AP8–13 先冻结身份、事件和 DIP；AP14–20 解决真实多模板工厂与文档语义；AP21–27 接入共享依赖，AP28–33 验证跨窗代次和背压。正式切换前复测真实编译视图、并发写入、长时间挂卸、进程峰值、十窗口系统唤醒、关闭取消及混合 DPI。未通过前保持现有生产入口。
