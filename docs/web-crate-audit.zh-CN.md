# L0–L1 · ruvue-web 架构决策

基线为本地 main 与 codex/script-api 共有的 02c7a93。范围以 [S1–S9 封版](web-api-migration.zh-CN.md) 为准。事件整合分支及其他 Ruvis 工作树上的新能力不计入基线。以下 L0–L1 记录拆分前的决策。

**结论：有条件拆分。** 首批只提取能脱离组件、窗口、VM 和渲染器单独测试的值类型与借用式选择器。长期由 Web API 专项维护这些规则和跨语言测试，资源所有者负责执行。若拆分需要第二份节点数据、另一套命令协议或同步宿主往返，则保留原位置。

## L0 · 依赖与调用路径

在仓库根运行 `cargo metadata --offline --locked --no-deps --format-version 1` 检查本地直接依赖，另查独立的 crates/ruvue-v8/Cargo.toml。箭头表示包依赖，省略外部库及无关边。

- ruvue → ruvue-runtime → ruvue-view。ruvue 另直接依赖 ruvis，QuickJS 和 V8 可选，两个引擎适配器都依赖 runtime。ruvue/src/lib.rs 已导出 runtime 的 app。
- ruvue-build → ruvue-backend-ruvis → ruvue-compiler → ruvue-parser、ruvue-view。backend 也直接使用 view。CLI 同时使用构建侧和运行侧。
- **生成器与生成物有不同的依赖。** backend 的 Cargo.toml 没有直接依赖 Ruvis。其 src/emit/web.inc 在生成的宿主中实现 WebTree、调用 Selector::parse、读取 scene.layout_bounds。不能依据生成代码的 use 给生成器补 runtime 或 ruvis 依赖。

Rust 的 Host::document 创建持有 Host 的 Document，WebElement 持有 Host 与 instance。references/transport.rs 负责命令、结果和错误，宿主用现有挂载与布局执行查询。脚本侧由 emit/live.rs 装配 emit/web/*.js。涉及宿主的操作沿用现有路径，纯 JS 运算可在 Worker 同步完成。几何值的计算与获取布局的时序是两个独立问题。

### 独立验证

另一个只读评审独立检查了提取边界、发布顺序与测试覆盖。另在仓库外创建临时 Cargo 工程，唯一直接依赖为开启 derive 的 serde。通过 #[path] 引用原 geometry.rs 和 selectors.rs，提供原 UnsupportedSelector 定义与 Serialize 导入。通过 3 项原几何测试和 1 项选择器测试。后者只取 references/tests.rs 中 Rows 与 borrowed_queries_and_identity 在创建 Host 前的部分，覆盖 6 个非法选择器和 10001 个键中 10000 次命中。未验证节点身份、真实挂载、双 VM 或发布流程。这说明代码可分离，不能据此认定迁移已经通过验收。

## L1 · 唯一所有者及依赖决策

唯一新增的内部依赖为 **ruvue-runtime → ruvue-web**。新库只需标准库与 serde 派生，禁止反向依赖 runtime、view、编译器、后端、Ruvis 或 VM。作为独立 Cargo 构建单元随框架同版发布，首期不新增应用入口。保留 ruvue::app 的现行路径，直接 pub use 同一 Rust 类型，无包装结构、转换函数或旧别名。

下表中 references 位于 crates/ruvue-runtime/src/app，emit 位于 crates/ruvue-backend-ruvis/src。

| 所有者 | 文件与职责 | 迁移约束 |
|---|---|---|
| ruvue-web | references/geometry.rs 的 DomPoint、DomMatrix、DomRect 与纯测试 | 保留 f64、Serialize、负尺寸边界、矩阵顺序及奇异矩阵结果。布局读取仍在宿主 |
| ruvue-web | references/selectors.rs 的 Selector、Tree 和 references.rs 的 UnsupportedSelector | 同步移动错误类型。保留现有受限文法和借用生命周期。Tree 继续由宿主本地 WebTree 实现，禁止复制 DOM 或合并 CSS 文法 |
| runtime | references.rs、dom.rs、transport.rs、listeners.rs、observation.rs、canvas.rs、effects.rs 及任务系统 | 句柄身份、失效、命令、回调与取消归组件和会话。不可将整个 WebOp/WebValue 或 Host 搬入纯库 |
| 生成宿主 | emit/web.inc、web_effects.inc、web_listeners.inc | 直接访问现有 Ruvis 场景，负责命中、裁剪、坐标、事件派发和资源操作。保留上一帧快照与异步队列限制 |
| view | crates/ruvue-view/src/web.rs | WebChanges、配额和 SCRIPT 由同一宏生成。live.rs 和 tools/web-bindings.cjs 消费此契约，首期原地保留 |
| 脚本绑定 | emit/web/ 下 geometry.js、events.js、observers.js、scheduler.js 等 | JS 对象身份、属性描述符、类型强制转换、回调与回收留在 Worker。引擎适配器不再实现一份规则 |
| CLI 与工具 | apps/cli/src/web_api.rs、ruvis.rs、tools/docs.py | 保持现有成员登记和能力说明来源，生成声明和 Rust/TS 探针。禁止在新库另建成员表 |

Window、Monitor、Drawing、Surface、GPU、VirtualGrid、Tasks 与诊断继续独立。事件传播、默认行为、观察器投递和节点卸载跨越组件与宿主，首期不拆。后续仅在已有纯函数可以独立验证时单独评估。裁剪边界相触与不可见节点在封版宿主可能都缺少布局信息，不推断相交，不新增几何接口，也不修改 Ruvis。

### 跨语言一致性

现有 geometry.js 独立执行部分计算。拆包本身无法消除这项差异。以 Rust 规则为基准，迁移前先固定共用输入与预期，在 Rust、QuickJS、V8 上对照，TS 使用同一绑定并做严格类型检查。覆盖负尺寸、齐次点、变换顺序、奇异矩阵、非法选择器、无匹配、失效句柄。比较可观察值和约定的错误映射，区分 Rust Option 与 JS 规定的表示。保留同步调用时序，禁止为一次纯数值运算引入 UI 消息或轮询。若出现差异，先复现并修复，禁止更新快照掩盖差异。

## 后续迁移顺序与停止条件

1. **L2** 从最新主线重核上述文件和事件整合差异，先建立对照用例。创建包时同时迁入几何及测试。登记 workspace、版本、runtime 依赖、锁文件及独立 V8 和示例工程。tools/rehearse.py 的 PACKAGES 在 runtime 前加入新包，apps/cli/src/toolchain.rs 的 FRAMEWORK 同步登记。tools/web-seal.py 的显式测试包列表必须覆盖新库，核对测试名，避免静默漏测。
2. **L3** 原子移动选择器、Tree 与错误类型，拆分纯匹配及 Host 身份测试。删除旧定义，验证生成宿主仍可通过原 app 路径使用同一类型。在纯 Rust 消费工程确认未启用 VM。
3. **L4–L6** 仅复核事件、观察器和绑定所有权，逐项检查生成契约及重复定义。不得以迁移为由扩大标准范围、恢复旧接口、建立通用宿主 trait 或新增固定调度。未证明有收益的模块留在原处。
4. **L7** 检查 cargo tree 的普通与 feature 依赖、独立 V8 和离线发布演练。运行 cargo fmt --all --check、cargo test --workspace --locked、cargo clippy --workspace --all-targets --locked -- -D warnings 及完整 python tools/web-seal.py，另验热更新与真实宿主。声明摘要、能力范围和原用例必须保持，核实新库测试实际执行。独立评审 P0/P1 清零后结束。

每批单独提交，失败时整体回退该批代码、清单、锁文件和测试配置，不保留双实现。

## L2–L7 · 实施状态

- L2–L3 已在 [ruvue-web](../crates/ruvue-web/src/lib.rs) 集中几何值、借用式查询、Tree 与 UnsupportedSelector。runtime 通过同一组公开类型提供原 app 入口。运行时身份测试仍调用借用查询，新库直接测试几何及非法查询。新包随工作区参加离线打包演练，未上传。
- L4–L6 检查了宿主 WebTree、监听、观察器和调度。继续使用既有资源和通知，未移动组件句柄或新建事件管线。生成宿主按 Ruvis 原生能力声明识别 Slider，未变更公开的 Web 成员。Rust、Node、QuickJS、V8 共用 crates/ruvue-runtime/tests/matrix.json，真实 Worker 用例见 tools/web-pressure.py。JS 仍在 Worker 同步执行几何运算。
- L7 通过 tools/web-seal.py 运行含新包的封版检查。使用 Ruvis 坐标工作树 141f46d，不改动其源码。独立架构复核未发现 P0/P1。发布前仍需对实际发布提交运行完整验收。

### 本轮验收记录

- 本地 Windows，Rust 纯路径依赖树未引入 QuickJS 或 V8。工作区 427 通过、50 忽略，独立 V8 14 通过。格式、严格 Clippy、离线打包演练和 Chromium 对照通过。
- 完整 Web 封版脚本两次通过。第二次使用独立目录构建的修正版 CLI。脚本内 Rust 与 CLI 205 通过、4 忽略，包含新库 4 项。双引擎通过共用矩阵、压力、预览、Studio 和监听器检查，稳定空闲区间零呈帧。另测 8 次热更新，P50 为 152 ms，P95 和最大值为 291 ms。
- 额外执行 CLI 默认忽略的 41 项真实宿主测试。首轮 31 通过，10 失败。更新样例、显式键盘行为及 Rust 诊断源码偏移后，分批复测全部失败项，按测试名核对无遗漏。以上各套件有交集，不能相加。
- 自定义 ARIA 控件显式声明焦点和键盘处理。Choice 的 Tab 未取消默认行为，因此重置后焦点移至下一控件。Groups 的选择更新与 PointerGroup 的锁定检查、停止冒泡均由样例逻辑完成，不能推断 ARIA 角色自带行为或普通 div 具备原生禁用语义。
- 独立评审覆盖初始迁移、诊断修正和最终样例变化，未发现未解决的 P0/P1。没有修改 Ruvis 或发布声明。
