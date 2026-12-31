# Rust 原生化影响审计

本次仅审计。Ruvue ac2bcbf3、Ruvis b911b2d6，均取自 standard-api，并由两个远端 js-archive 分支保存。结论只适用于这对快照。

最值得先验证的方向是缩短原生事件往返、减少状态投影及失效范围。纯 Rust 已经能绕开 VM。单独删掉两个引擎不能保证冷构建、内存或帧时间改善。若只为了维护成本，可独立决定停止发布脚本支持，不必同时改变线程模型。

## RN0　可重复的原生基线

Windows 本机，调试版 CLI，Release 应用，离线依赖与 Skia SDK 已就绪，Cargo 最多 6 个构建任务。设置 RUVIS_PATH 指向固定快照，RUVUE_CACHE_DIR 指向新空目录。连续两次执行下列命令。

```powershell
target/debug/ruvue.exe test examples/rust-counter/Counter.rv --release --scenario examples/rust-counter/test.json --engine native --json
```

| 项目 | 结果 |
|---|---|
| 首次 / 复用宿主，含场景执行 | 98.351 s / 0.627 s，各一次 |
| 状态 | 两次 ok，requiresVm 均为 false，cached 由 false 变 true，各 8 步 |
| 应用文件 | 15,101,440 B |
| 进程启动至收到就绪行 | 18.08 / 17.45 / 17.54 ms |
| 宿主自报 readyMs | 12.11 / 11.79 / 12.11 ms |
| 点击耗时每轮中位数 | 0.286 / 0.296 / 0.303 ms |
| 点击耗时每轮 P95 | 0.365 / 0.413 / 0.379 ms |
| 采样末私有字节 / 峰值工作集 | 3,907,584–3,956,736 / 15,052,800–15,089,664 B，均 5 个线程 |

以 JSON 返回的 executable 新启三个进程，参数为 {"command":"measure"}。从启动前计至读完首行。每进程依次按行发送包含 10、100 个 {"click":"Increment"} 的数组，首批预热，第二批取返回的 ms 排序，第 95 项为 P95。退出前读取 psutil memory_info。软件预览不测可见窗口首帧、GPU 提交或输入到显示的延迟。峰值工作集包含共享页。缓存冷启动未清空系统缓存，不能据此推算 CI 时间。

另将 Counter.rv 的栈末尾分别插入 100、1000、10000 个空 div，写入 target/rn-audit/Scale.rv。每档独立启动三次调试 CLI，执行 check target/rn-audit/Scale.rv --ui --engine native --json，全部成功。墙钟毫秒分别为 241/222/231、429/441/424、2568/2391/2143。只覆盖前端检查，未测大型动态列表、链接及布局。规模增长值得单独拆分解析、语义检查与生成耗时。

## RN1　删除范围和反向依赖

用 cargo tree --locked --offline -p 包名 -e normal,build --prefix none --format '{p}' 按包名去重，包含根包，不含开发依赖。

| 默认入口 | 包名数 | Oxc 系列 | 原生化影响 |
|---|---:|---:|---|
| ruvue |111|0|移除显式引擎 feature、再导出与引擎选择入口 |
| ruvue-runtime |23|0|仍有引擎 trait、脚本胶水、动态值和共享调度 |
| ruvue-build |112|14|编译器和后端进入构建图 |
| ruvue-cli |125|14|同样需要单独处理模板语法 |

默认图均未引入 V8 或 QuickJS。Ruvis 的 crates 清单未发现这两种引擎依赖。保留 Ruvis 窗口、输入、绘制、资源生命周期，不下沉模板或组件协议。

crates 和 apps 下受 Git 跟踪的 src 中，rs、js、inc 共 279 文件 110849 行。JS 文件与两引擎适配库并集约 3928 行，占 3.54%，含空行、测试和工具。这只是显式入口规模。另有编译器 setup 系列约 1560 行、Rust adapter 系列 1145 行、native_view/script.rs 742 行，需要按调用者拆分，不能相加当作可删量。

- 直接退役候选包括 ruvue-v8、ruvue-quickjs、运行时 reactive.js、脚本模块加载、VM 回调与二进制缓冲区桥接。先迁移消费方，再删 workspace 成员、特性、锁文件依赖、打包和发布配置。
- 受影响消费方包括 CLI 的引擎参数、生成宿主、脚本项目模板、开发重载、编辑器补全、类型声明、示例、文档与能力清单。显式标注 ts 的 .rv 在 examples 有 31 个，在 tools 有 192 个，后者另有 183 个显式 js。仅按标签统计，默认脚本、混合组件和代码内联夹具还须按实际入口分类。
- 检查 .github/workflows/verification.yml、tools/ci-baseline.json、事件矩阵、CSS 批量宿主和发布脚本。原有 168 个批量项中应逐项核对 46 个 QuickJS 项的断言归属。保留 Chrome 自动化、前端工具所用 JS 和浏览器参考运行。它们不要求产品嵌入 VM。
- 每条旧断言登记原场景、对应 Rust 场景、比较对象、平台和移除理由。事件传播、同步取消、几何、Canvas 像素与资源释放迁入 Rust。仅引擎行为随产品能力退役，单独报告。原版 JS WPT 只能作为外部参考或存档，Rust 等价断言单列，不能报告为原始 WPT 通过。

## RN2　调度与状态所有权

Counter 的生成源码含 Worker::mount 和 NativeView::mount_window_worker，不含 ScriptEngine 或 ScriptRoot。生成路径见 ruvue-backend-ruvis/src/emit/development.rs 的 worker_source_for，原生与脚本共用若干模板片段。源码出现次数不能当作每次事件的复制次数。

| 位置 | 现有职责 | 原生方向与验收约束 |
|---|---|---|
| runtime/src/worker.rs | 独立线程拥有行为对象，处理事件、监听、提交、查询、让出与关闭 | 先测排队和同步等待。仅对可控短回调试验同线程调用，避免持可变借用重入。慢任务、线程亲和及关闭仍需明确所有者 |
| runtime/src/session.rs、host.rs | 传递快照、索引和 Patch，UI 应用更新 | 保留原子提交、版本和卸载隔离。先减少重复投影与分配，再决定是否内联会话 |
| runtime/src/native_view.rs、emit/rust_behavior.inc | Rust 类型状态与字段访问，另有脚本工厂分支 | 继续由 Rust 对象拥有状态。删除脚本工厂后复测嵌套组件、作用域插槽、列表身份和热更 |
| runtime/src/lib.rs、ruvue-view/src/lib.rs | 动态 Value 与类型化 Scalar、共享行并存 | 原生字段保留整数、浮点、缺省及共享字符串或行的语义。逐项核对 Undefined、Null、Absent，避免把索引经浮点往返或把所有值转 JSON |

上表 runtime 指 crates/ruvue-runtime。Worker 及子模块约 1858 行、Session 411 行，共享职责不能归为 JS 成本。事件同步取消必须在默认动作前生效。观察器、下一帧、任务完成、解绑及卸载后迟到消息需验证顺序。避免把阻塞回调迁进 UI 线程造成掉帧。

## RN3　编译器与模板

ruvue-compiler/src 的 rust.rs、rust/adapter.rs、rust/adapter/synchronous.rs、rust/composition.rs、setup.rs、setup/modules.rs、template.rs 均涉及 Oxc。template.rs 用 mjs 表达式解析，rust.rs 也借用表达式与脚本降级逻辑。Rust 函数和类型解析与模板表达式是两个问题。

1. 先锁定纯 Rust 模板语料，包括条件、循环、属性路径、事件参数、运算符优先级、三元与可选访问、插槽及非法输入。逐项记录现有接受或拒绝结果与源码位置。
2. 移除脚本 setup、模块、混合适配和脚本重载前，分离 Rust 仍调用的表达式处理。第一阶段允许构建工具保留 Oxc，不改变 Vue 模板语法。
3. 只有构建剖析证明值得替换，才采用受限表达式解析并直接输出已有绑定计划。比较诊断、绑定结果和执行结果，删除旧解析路径。无需引入另一套 AST 常驻运行时。

## RN4　RVUI 与迁移顺序

ruvue-view/src/binary.rs 当前 FORMAT 9、IR_VERSION 42。View 的 script 与 bridge 可选，Bridge 同时持有 slots、arrays、flags、kinds、catalog、adapter、plan。lib.rs 的 Plan.script_factories 和 binary/codec.rs 的记录顺序、开发宿主 document_header、NativeView 工厂查找共同构成读写链。可选字段为空不代表有大块脚本数据。

保留节点、样式、资源索引、事件位点和原生绑定计划。逐个确认 catalog、engine 等字段在检查器、开发模式和静态产物中的消费者。移除脚本源码、工厂、适配器和专用标识时，同批修改生成端、解码器、重载及缓存键。按布局和语义变更更新格式与 IR 版本，旧包明确报错并要求重建，不保留双解码。以静态、Rust 组件、嵌套列表三类产物对照编码大小、解码分配、资源引用、增量失效和全量渲染等价性。

### 下一阶段决策门槛

| 顺序 | 实验与退出条件 |
|---|---|
| RN5 | 先给现有事件链分段计时，比较原路径与原生直接派发。同步取消、重入、焦点、输入法、拖动和卸载顺序全部一致才继续 |
| RN6 | 独立试验类型化字段差量与单次布局提交，记录每次变更的复制字节、分配、失效节点和布局次数。与全量结果逐帧比对 |
| RN7 | 同机同配置交替 A/B，分别测两个变量及组合。覆盖 Counter、文本、滑块、虚拟列表、100 至万节点及样式热更。报告冷暖构建、链接、首帧、内存、P50/P95/P99、60/120 Hz 超预算帧。无稳定收益或有行为回退则放弃相应改造 |
| RN8 | 先迁移场景和文档，再退出脚本入口与引擎，最后统一 RVUI 和缓存。分开核验默认依赖、生成宿主、发布包、CLI 诊断及原生断言清单。性能实验失败不妨碍单独清理脚本 |
| RN9 | 独立审查断言迁移、残留依赖与发布边界，完成跨平台、真实 GPU 和系统输入验收后再决定合入。回溯使用 js-archive |

本次没有运行脚本回归，也没有测量删除后的性能。RN5 以后均为建议，未更改框架、CI、冻结基线或主线。
