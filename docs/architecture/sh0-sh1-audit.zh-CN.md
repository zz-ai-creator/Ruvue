# SH0–SH1 · Ruvue 测试宿主与应用隔离架构审计

[现有模块所有权](ownership.zh-CN.md) · [AG4–AG8 装配契约](ag4-ag8.zh-CN.md) · [实测记录](sh0-sh1-evidence.json) · [SH2–SH9 计划](sh2-sh9-plan.zh-CN.md)

**建议先复用已编译宿主，继续用独立进程作对照。同进程跨文档复用要等到旧实例确实关闭，动态数据可释放，错误可以向上报告。** 首个候选限定为离线 `inspect/software`，一个宿主同时只运行一个用例。用户应用、桌面窗口和正式门禁保持原样。此次完成 SH0 现状审计与 SH1 责任划分，SH2–SH9 尚未实施。

## SH0 · 证据边界

| 对象 | 核对结果 |
|---|---|
| Ruvue | `a7ef3dbae8c5f768e34919a9e3380457ebbf5f76`，含已跟踪的 CSS 原型。与本地 `main` 的 `a4bf19ad5023ca2df0f02d60b666d84c09283dbc` 比较，`crates/` 和 `apps/` 下只有 `parity/Editor.rv` 夹具差异，生产代码相同。结论适用于这份快照 |
| Ruvis | 对照工作树 `141f46d10cebdb4fcd2ef0cac169124ff01c64c1`。只读核对。测试壳使用现有能力，未改 Ruvis。运行时与引擎契约测试没有启动真实窗口 |
| 审计方式 | 三份独立只读审查分别覆盖宿主与装配、运行时与并发、脚本与 Web 隔离。交叉核对源码，运行定向测试和一个阻塞作业实验。风险等级按能否安全准入同进程复用划分 |
| 准入边界 | 功能冻结。所有生命周期名称用于设计讨论。没有增加公共方法、改动依赖、修改 RVUI、变更应用引擎默认值或创建新生产库。Sandbox 描述一次运行的状态隔离范围，不提供对不可信脚本的安全隔离 |

### 从生成到撤销

| 路径 | 当前行为和证据 | 可复用程度 |
|---|---|---|
| CLI 生成、缓存和启动 | [ruvis.rs](../../apps/cli/src/ruvis.rs#L457) 选择 `inspect` 或 `desktop`，生成宿主和视图。[缓存键](../../apps/cli/src/ruvis.rs#L1249) 依据宿主分支选用规范化入口路径或生成源码，并包含构建配置。Cargo 继续检查新鲜度。[离线执行](../../apps/cli/src/ruvis.rs#L579) 另起进程，有动态文档时通过标准输入传入 | [缓存租约与构建锁](../../apps/cli/src/cache.rs#L213) 用途不同。Rust 开发宿主的返回对象仍持有 `build.lock`。长驻前应先固定不可变产物，再释放独占构建锁。编译、链接、进程、实例四项分别计数 |
| 离线测试 | [Preview](../../apps/cli/src/ruvis_preview.inc#L61) 组装 Scene、Live、Bridge、输入和时钟。`measure` 的 `remount` 重建同一文档的 Preview。`test` 执行原场景逐步断言。析构调用两秒 `shutdown`，失败只记录到标准错误 | 复用现有输入路由、场景步骤和诊断。不能把同文档重挂当成跨文档加载，也不能让步骤通过掩盖关闭失败 |
| 桌面开发 | [宿主选择](../../crates/ruvue-backend-ruvis/src/emit/development.rs#L575) 只为含 Rust 行为的开发桌面宿主生成可替换槽，未指定 `--watch` 时也可编入。是否监听另行决定。部分脚本经混合路径进入。[watch](../../crates/ruvue-backend-ruvis/src/emit/watch.inc#L62) 等待空闲、捕获和输入法组合结束，校验修订，试投影与试布局，提交后复用匹配实例 | 适合保态迭代。提交前拒绝且恢复成功可保留受管状态。发布新文档后 `revise/sync` 仍可能失败，不能承诺该阶段完整回滚 |
| 静态发布与打包 | [生成模式](../../crates/ruvue-backend-ruvis/src/emit/development.rs#L372) 区分静态代码、开发文档和打包视图。[静态模板](../../crates/ruvue-backend-ruvis/src/emit/live.rs#L2772)、[绑定计划](../../crates/ruvue-backend-ruvis/src/emit/static_view.rs#L250) 与绑定工厂由构建决定 | 保留各自加载语义。静态常量可常驻。动态批测无法替代独立发布产物、原生依赖或跨引擎验收 |
| CSS 原型 | [driver.rs](../../tools/css-compat/batch/driver.rs#L30) 暂存首份桌面文档，直接换槽，校验旧文档强引用。[scenario.rs](../../tools/css-compat/batch/scenario.rs#L53) 手建状态并发送激活，等待唤醒端断开 | 仅证明六个 Rust 模板及颜色变体的局部像素和顺序。未跑完整按键路由，也未确认后台作业退出。不要把私有换槽和手写输入复制到其他套件 |
| Web API 本地探针 | 既有 82 份 TS 场景在 V8、QuickJS 独立程序正逆序各过 992 步。每例独立进程，使用已准备的 IR。生成物在本机忽略目录，未形成仓库验收入口 | 支持按引擎复用可执行文件。没有验证同进程隔离、82 份 Chrome 对照或所有 Rust 行为。约 3–4 秒的单引擎重放耗时不含构建和打包 |

### 发现与风险

下列 P0 阻断同进程重载准入。P1 必须在封版前解决或明确隔离到原有独立验收。风险描述仅限已核对的实现。

| 编号 | 证据 | 判断与处置 |
|---|---|---|
| P0-1 文档跨代 | [开发宿主](../../crates/ruvue-backend-ruvis/src/emit/development.rs#L871) 的非 watch 路径将 `Document` 一次性安装到 `OnceLock`。同文件 659–671、753–759 的混合工厂与工作线程分别读取适配器和 `document().plan`。适配器按模式来自静态字面量、动态文档或桌面 `INITIAL` 首份副本。[模板闭包](../../crates/ruvue-backend-ruvis/src/emit/development.inc#L189) 也会保存文档 | 仅换全局指针或 UI 线程局部变量会留下跨代读风险。SH2 在启动前固定同一代的文档、绑定计划、适配器和工厂，按所有权传递给线程 |
| P0-2 动态数据常驻 | [脚本字段](../../crates/ruvue-backend-ruvis/src/emit/development.rs#L827) 将独立脚本正文传入 [symbol](../../crates/ruvue-backend-ruvis/src/emit/development.inc#L9)。池对不同值使用 `Box::leak`，计费超过 16 MiB 会 panic，标题、标识及处理器名称也可能入池。[Worker::spawn](../../crates/ruvue-runtime/src/session.rs#L259) 要求源码和类型表为静态借用，`Session::mount` 只临时借用源码并保留静态类型表。[ScriptRoot](../../crates/ruvue-runtime/src/native_view/script.rs#L292) 存在静态借用 | 释放文档不足以回收动态字符串。SH3 审查完整引用链。保留编译期真正固定的常量，动态输入须可回收。82 例的 79 份不同脚本文本按池公式约 3.29 MiB，属于估算，尚未在同一进程复现耗尽 |
| P0-3 关闭回执不充分 | [Worker](../../crates/ruvue-runtime/src/worker.rs#L828) 发起关闭、排空回复并等待断连。超时会取消。请求槽已满也可能先强制取消，随后断连仍返回成功。`Drop` 仅发取消。根 [unmount](../../crates/ruvue-runtime/src/native_view.rs#L1454) 遇清理错误仅输出日志。[NativeHub](../../crates/ruvue-runtime/src/native.rs#L98) 析构会主动移除唤醒函数 | 工作通道断连、唤醒端断连、钩子成功、作业结束是不同条件。SH4 分别验证。SH5 在报告成功前汇总关闭结果。不得仅凭无输出、无强引用或 `shutdown` 成功判定干净 |
| P0-4 异步工作越界 | [Tasks](../../crates/ruvue-runtime/src/tasks.rs#L562) 启动线程，析构撤登记并协作取消。[图片线程](../../crates/ruvue-backend-ruvis/src/emit/images.inc#L28) 和 [原生作业](../../crates/ruvue-runtime/src/native.rs#L204) 也有独立退出路径 | 本轮 20 次受控实验均能在旧作业仍阻塞时收到关闭成功。不能用旧结果不再投递推断线程已退出。SH4 核实终止或隔离，超时后淘汰旧进程，禁止继续下一例 |
| P0-5 端口跨代和停泵 | [Host](../../crates/ruvue-runtime/src/app.rs#L119) 可克隆并持有窗口及唤醒回调。[Web 调用](../../crates/ruvue-runtime/src/app/references/transport.rs#L218) 由 UI 认领后继续等待真实结果，释放请求另行排队 | 关闭时若 UI 停止处理请求，可能与等待卸载的 Worker 互相阻塞。SH4 先拒绝新业务请求，保留旧代清理通道，处理已认领操作，最终撤销回调。外部副作用无法撤回时不得声称已回滚 |
| P1-1 清理失败与脚本作用域 | [组件清理循环](../../crates/ruvue-backend-ruvis/src/emit/components.js#L327) 中首个抛错可能中断余下清理。[脚本会话关闭](../../crates/ruvue-runtime/src/session.rs#L250) 直接释放引擎。混合路径有独立 [卸载钩子](../../crates/ruvue-runtime/src/native_view/script.rs#L499) | [纯脚本子组件](../../crates/ruvue-backend-ruvis/src/emit/components.rs#L1385) 未传 `__rvNativeScope`。[导入逻辑](../../crates/ruvue-compiler/src/setup/modules.rs#L149) 可借卸载钩子解绑事件，但原生调用可能没有同级作用域。SH4、SH7 应保留根与 VM，单独销毁子组件验证迟到回复。清理错误应可观测，不能据引擎销毁推断所有钩子执行成功 |
| P1-2 复用条件与证据 | [CLI](../../apps/cli/src/ruvis.rs#L305) 的 `check --ui` 指纹对应桌面开发配置。[原生验收](../../tools/css-compat/native_hosts.py#L56) 同时校验执行路径、步骤和不同宿主 | 离线分组依据实际生成宿主和构建配置。不能用桌面指纹、相同签名或像素相同代替。SH8 固定输入和产物，SH9 保留 CLI、静态、脚本及平台专项 |

### 核查结果

本轮在未修改生产源码的基线运行 Rust 测试。运行时含 texture 特性通过 111 项，5 项性能或大规模测试按原配置忽略。V8 独立契约通过 14 项，QuickJS 契约通过 16 项，共通过 141 项。V8 首次因 Windows 跨盘创建符号链接报 1314，切换至与 Cargo 注册表同盘的独立构建目录复验通过。未修改权限、依赖或工具链。

额外的只读实验在忽略目录内运行临时探针。用 `Worker::mount` 挂载持有 `Tasks<()>` 的组件。将 `latest` 作业阻塞在通道上，确认开始后调用 `shutdown`。先检查卸载钩子已发信号、根已关闭、取消令牌已置位、作业还未越过阻塞点，再主动放行并检查任务端口没有旧完成项。20 次均符合这一时序。实验说明作业可活过组件关闭，未观察到跨实例写入，也未证明所有资源均能释放。

已有 CSS 原型和 Web API 试验只作历史参考。本轮未执行千例加载、真实窗口、GPU、IME、Chrome 全量对照、CI 或正式封版。现有结果不构成 SH8 或 SH9 放行依据。

## SH1 · 职责和资源所有权

**所有权按生命周期划分。** Shell 负责复用与调度，Runtime 负责执行和清理，一份 Sandbox 包含从成功加载到完成卸载之间的所有应用状态。Runtime 是已有实现层，每个活动会话使用它的独立实例。首次实现沿用现有包，避免复制解释器、场景执行器、Web 树或注册表。

| 责任方 | 职责与唯一写入点 | 不进入该层的状态 |
|---|---|---|
| 工具与装配负责人 | `apps/cli` 选择模式、分组、启动、收集证据。`ruvue-build` 解析项目、依赖、能力、产物与缓存。测试工具提供用例、参照与断言 | 组件状态、物理节点、Web 行为实现 |
| Shell 宿主负责人 | `ruvue-backend-ruvis/src/emit` 生成实际宿主。复用现有 Preview，控制活动会话、代次和关闭结果。桌面由原窗口路径持有系统循环与窗口租约 | 不把单个用例的脚本、节点、监听和定时器存成全局状态 |
| Runtime 负责人 | `ruvue-runtime` 拥有 Worker、NativeView、Session、Tasks、Host、实例提交撤销和资源释放。提供可观察的关闭结果 | 不选择 CLI 命令、依赖 Cargo 或直接决定使用哪种脚本引擎 |
| Sandbox 所有者 | 每次加载由宿主创建一份运行实例，串行独占当前文档和 UI，内部资源由下表各所有者释放。进程复用依赖完整关闭回执 | 无需单独 crate，无需对应用公开测试接口。不能用新一轮覆盖旧一轮的未决状态 |
| 编译、协议与标准负责人 | compiler 生成计划，view 定义并校验传输结构，css 与 web 保持纯规则职责。适配器实现引擎语义。Ruvis 继续提供原有场景、布局、绘制与输入 | 不为 reload 添加兼容格式、第二套 DOM、库特例或 Ruvis 底层接口 |

### 哪些对象可以留下

下表最后一列是拟定的复用条件，包含当前尚未满足的要求。每个进程可持多个不可变产物引用，每个测试宿主同时只拥有一个运行实例。组件与窗口内的资源随该实例结束而退出。

| 资源 | 当前持有者与作用域 | 关闭或复用条件 |
|---|---|---|
| 宿主二进制、编译能力、原生工厂 | 构建产物。CLI 和 build 负责选择，长驻宿主只读使用 | 引擎、执行模式、配置、实际生成代码、依赖与资源来源匹配才复用。启动后固定版本，不长期占用可写 Cargo 目录或构建锁 |
| V8 平台、图像加载策略 | [V8 初始化](../../crates/ruvue-v8/src/lib.rs#L78) 与 [自定义加载器](../../crates/ruvue-runtime/src/images.rs#L12) 进程级 | 平台可留。加载器若携带用例状态，或需要切换加载策略，隔离进程。应用可见的时钟、随机种子与环境配置不得隐式跨例继承 |
| 文档、样式表、闭包、脚本文本、绑定符号 | 动态输入目前可能经全局槽和静态借用存活。目标归当前加载代，Worker、UI 和工厂持同一份快照 | 在所有读者完成后释放。固定 Rust 常量可留，动态文本和标识不得永久进入符号池 |
| 场景与输入 | [Preview](../../apps/cli/src/ruvis_preview.inc#L43) 或 [WindowState](../../crates/ruvue-backend-ruvis/src/emit/desktop.inc#L61) 持有或协调 Scene、Live、Bridge、编辑状态、输入队列和逻辑时钟 | 销毁本例场景、焦点、选区、捕获、合成、滚动和帧。下例从指定视口、DPI、主题、时间零点重新构建 |
| 组件和 Worker | [NativeView](../../crates/ruvue-runtime/src/native_view.rs#L1745) 管理实例、键与提交。Worker 管每个根的通道 | 复用子先于父的清理顺序。已提交实例离开一次，未提交实例清除候选资源，确认关闭，不复用旧句柄和任务端口 |
| 引擎与微任务 | 纯 Rust `mount_worker` 不需要 VM。独立脚本持 Session，混合组件可按需共享本轮 [ScriptSession](../../crates/ruvue-runtime/src/native_view/script.rs#L565)。[V8](../../crates/ruvue-v8/src/lib.rs#L78) 同线程只允许一个活动 isolate。[QuickJS](../../crates/ruvue-quickjs/src/lib.rs#L52) 创建各自 Runtime 和 Context | 每轮新建所需引擎实例。先清理允许执行的卸载钩子，再释放回调、微任务、上下文与引擎。中断时记录跳过的钩子，不能把 `RUVUE_VM_AUDIT` 创建记录当成销毁证据 |
| Web API、监听与观察 | [订阅](../../crates/ruvue-runtime/src/app/references/listeners.rs#L227)、[WebHooks](../../crates/ruvue-backend-ruvis/src/emit/standard.inc#L123)、[WebEffects](../../crates/ruvue-backend-ruvis/src/emit/web_effects.inc#L14) 和 [脚本调度器](../../crates/ruvue-backend-ruvis/src/emit/web/scheduler.js#L127) 按组件、窗口或场景持有 | 清空监听、观察器、动画、计时器、帧回调、请求和释放队列。撤销逃逸的旧 Host，旧元素不可命中新场景重用的数值 ID |
| 异步、原生对象、图片 | `TaskPort` 管登记，组件持 `Tasks`，Bridge 持 `NativeHub`，图片票据和工作线程有独立生命周期 | 取消、禁止迟到投递、确认退出分开验证。清理挂起 Future、阻塞发送、对象表、外部句柄与图片通知。未确认终止的外部作业不能进入可复用路径 |
| 图形与桌面外部资源 | [GraphicsPort](../../crates/ruvue-runtime/src/graphics.rs#L185) 保存弱引用，实际源、[纹理租约](../../crates/ruvue-runtime/src/surface/texture.rs) 和 [窗口租约](../../crates/ruvue-runtime/src/app/windows.rs#L131) 各有持有者。桌面窗口事件有[线程局部路由](../../crates/ruvue-backend-ruvis/src/emit/desktop_events.inc#L13) | 按原路径释放并拒绝迟到帧。系统剪贴板、文件和网络等外部副作用与真实 GPU、输入法、多窗口继续独立验证。不得承诺用例卸载能撤销外部写入 |
| Chrome 参照 | 测试工具持浏览器与页面 | 无脚本、自包含的 CSS 可复用预热页面。涉及全局变量、存储、监听器和定时器的用例使用新浏览器上下文。关闭页面后核对残留，浏览器状态不进入 Ruvue 会话 |

### 生命周期决策

下列操作为宿主内部职责名。它们尚未构成统一的公共 API。每次全新加载取得新的运行代次，同代的热更新单独维护修订号。既有组件身份与键继续按原规则解释。旧代消息必须在访问新状态前被排除。

| 操作 | 进入条件与成功结果 | 失败处理 |
|---|---|---|
| `load` | 空闲时先校验输入、版本、能力、工厂和引擎，再构造实例并完成初始提交。只有提交成功后才对外接受操作 | 校验失败保持空闲。部分构造失败也要清理，确认无残留才能再次加载 |
| `hot_update` | 运行中且满足既有空闲条件。使用 [try_reproject](../../crates/ruvue-runtime/src/worker.rs#L673) 与 watch 路径试投影。兼容的实例、键与状态可保留 | 发布前拒绝并确认恢复成功才可继续。提交后失败要报告实际状态，无法确认一致时关闭并停止复用。确认消息不能充当旧作业已退出的证据 |
| `unload` | 停止新业务输入并冻结旧代，按下述顺序关闭。成功回到空闲。重复关闭不重复执行钩子 | 已超时、线程失联、释放失败或清理结果不明，记录最后阶段、对象及原因，停止接收下一例 |
| `reload` | 可先预检 B。正式切换严格执行 A 完整卸载、关闭确认、B 全新加载。即使输入相同也不得保留组件身份或 VM 全局状态 | 预检拒绝保留 A。A 卸载失败不启动 B。A 已关闭而 B 挂载失败，确认清理后为空闲，不隐式恢复 A |
| `shutdown` | 停止接收批次，必要时先卸载当前实例，再退出进程级服务和 Shell | 显式报告失败。由外部执行器限时回收失效进程，保留失败记录，不能通过重启抹去用例失败 |

[Worker 发送决定](../../crates/ruvue-runtime/src/worker.rs#L695) 后不等待 [finish_reproject](../../crates/ruvue-runtime/src/native_view.rs#L1578) 完成。恢复旧投影可能失败，提交后的实例清理错误也可能只写日志。[共享 VM 全局写入和外部 I/O](../guide/reload.zh-CN.md) 无法回滚。

**关闭顺序**由宿主负责人协调，Runtime 与引擎适配器分别报告各自范围的完成状态。

1. 关闭业务入口并使旧代对外失效，停止新计时、通知和任务。分开处理尚未认领的请求、已认领的请求和仅用于释放的消息。旧端口永远不能指向新实例。
2. 在旧 Scene、宿主清理服务和脚本环境仍有效时，取消任务路由并运行组件清理。等待期间继续服务必要的旧代释放与回复，避免 UI 和 Worker 相互等待。不得再次进入普通业务派发。
3. 卸载所需服务用完后，先关闭相关发送入口，唤醒等待中的 Future，排空或断开阻塞中的结果通道。`NativeHub::drop` 会唤醒阻塞者，图片线程也依赖发送端断开。不得在仍持有退出所需端点时直接等待线程。
4. 核对 Worker、脚本、原生作业和图片工作的终止结果。分别记录正常关闭、强制取消、钩子跳过和失败。继续其他可清理项并汇总错误。没有旧读者后释放文档、场景及剩余端口。超出关闭预算的进程退出批次。
5. 用活动对象、未决请求、旧代投递与进程资源采样签收。仅当结果可核对且无未关闭项时复用 Shell。不可控外部 I/O 仍由专用测试隔离。

### 复用方案取舍

- **现在可以做的事**是复用同一可执行文件并独立启动，作为后续对照。测试数据包含原模板、CSS、脚本、资源、场景和断言。无需把每个样例都编译成一个完整宿主模块。
- **优先评估的实现**是让现有离线 Preview 一次只服务一个可释放实例。Shell 复用编译产物及初始化后的基础服务。Rust 保留纯原生路径，TS 的 Chrome 行为对照默认 V8，QuickJS 用同一场景单独自验。Web 的时间、事件身份和默认行为必须独立断言。
- **不采用的方案**包括强行清空全局静态引用、只替换 DOM、用保态 watch 模拟全新加载、重置脚本对象后复用旧 VM，以及在 CSS、模板、Web 各自复制一套宿主。它们都无法同时证明旧引用失效、挂起工作停止与行为一致。

## 附录 · 复现关闭与后台作业的时序

在独立临时 Cargo 工程中，以路径依赖指向审计提交的 `crates/ruvue-runtime`，启用 `texture`，将下列内容保存为 `src/main.rs`。也可用 `rustc --edition=2024` 链接该版本已构建的运行时。证据文件记录了下列源代码的 SHA-256，采用 UTF-8、LF，含末尾换行。

实验用两组通道精确控制先后关系，四秒只用于防止故障时无限等待。此处明确让作业在收到放行前保持阻塞。SH4 之后应另写受控的取消和超时测试，目标是关闭结果能如实区分各情形。

~~~rust
use ruvue_runtime::{
    Behavior, Patch, Result, Value, Worker,
    tasks::{TaskPort, Tasks},
};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};
const WAIT: Duration = Duration::from_secs(4);
struct Root {
    _jobs: Tasks<()>,
    unmounted: mpsc::Sender<()>,
}
impl Behavior for Root {
    fn action(&mut self, _: &str, _: &[Value]) -> Result<()> {
        unreachable!()
    }
    fn settle(&mut self) -> Result<Patch> {
        Ok(Patch::default())
    }
    fn unmount(&mut self) {
        self.unmounted.send(()).unwrap();
    }
}
fn main() {
    for _ in 0..20 {
        let port = TaskPort::new(|| {});
        let callback = port.clone();
        let (started, token) = mpsc::channel();
        let (release, block) = mpsc::channel();
        let (exited, observed) = mpsc::channel();
        let (unmounted, seen) = mpsc::channel();
        let mut worker = Worker::mount(
            move |_| {
                let mut tasks: Tasks<()> =
                    Tasks::attach(&callback, &("probe".to_string(), "first".to_string()));
                tasks
                    .latest(
                        "job",
                        None,
                        move |cancel| {
                            started.send(cancel.clone()).unwrap();
                            block.recv_timeout(WAIT).unwrap();
                            exited.send(cancel.is_cancelled()).unwrap();
                        },
                        |_, _| panic!("unexpected callback"),
                    )
                    .unwrap();
                Ok((
                    Root {
                        _jobs: tasks,
                        unmounted,
                    },
                    Patch::default(),
                ))
            },
            &[],
            vec![],
            || {},
        )
        .unwrap();
        worker.checkpoint(WAIT).unwrap();
        let cancel = token.recv_timeout(WAIT).unwrap();
        assert!(!cancel.is_cancelled());
        worker.shutdown(WAIT).unwrap();
        seen.try_recv().unwrap();
        assert!(worker.instance().is_closed() && cancel.is_cancelled());
        assert!(matches!(
            observed.try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));
        release.send(()).unwrap();
        assert!(observed.recv_timeout(WAIT).unwrap());
        assert!(port.next(Some(Instant::now() + WAIT)).unwrap().is_none());
    }
    println!(
        "20/20: worker shutdown acknowledged, unmount observed, token cancelled, job still blocked until explicit release, no old completion in port"
    );
}
~~~
