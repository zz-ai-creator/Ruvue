# Rust 组件窗口化实施计划 · M22.13～M22.18

> **已暂停。** M22.13 交互基准部分完成，保留焦点差异与测试记录。后续另行排期。当前优先执行 [M23.0](../../rust-first.zh-CN.md)。

**目标**　以普通 Rust 列表的交互为依据，在同一宿主复现窗口化收益，解释 GPU 实窗耗时，决定哪些列表可显式使用。

**架构**　Ruvue 保有完整的组件状态和列表投影。Ruvis 管理有界的场景行、输入及绘制。开发与 Cargo 使用相同的原生宿主实现。

**技术栈**　Rust、Cargo、Ruvis、AccessKit、Windows、ANGLE D3D11、Python 3.10+、psutil。

**设计依据**　[实施方案和数值门槛](../../m22-windowing.zh-CN.md)与 [M22.12 复审](../../m22-scaling-review.zh-CN.md)。以下文件名、接口、测试名和新参数是实施建议。

## 全局约束

- `R/` 表示 Ruvue，`U/` 表示 Ruvis。冻结 `58074df0eacb2ead73bee43f8960fa4e42b8fd32` 和 `3f582b91e00de8793a48dd4ff1ea2ff0d31938e1`。验证 CLI、Cargo 实际依赖和环境覆盖，禁止用相邻仓库未核对的 HEAD 替代。每轮使用独立输出目录。
- 全部主样例使用 `behavior=rust`、`engine=native`、`requiresVm=false`。保留 `Vec`、稳定键、业务生命周期和普通 `v-for`。不改变 TS/JS 的输入语义。既有像素差异、QuickJS 中断和预算保留。暂停 Rufluent。
- 沿用[第 7 节](../../m22-windowing.zh-CN.md#7-m2218-性能预算发布条件与证据)的采样与门槛。记录不适用、未执行及阻断，不得将缺测记为通过。模板和 CSS 改动在已预热的匹配宿主内编译及链接次数必须为 0。
- 下列新增测试先验证会捕获指定错误，再改实现。跨库改动各自验证、各自提交。需要新依赖时先验证锁定修订可独立检出，再同步 `R/crates/ruvue/Cargo.toml`、根锁及受影响的样例锁。不推送未经授权的后续阶段。

## 复核重点

1. 半行偏移下前插或反转不得额外产生滚动事件，见 M22.15。
2. 按住 Space 或鼠标滚走后，同屏位置的新行不能收到旧释放，见 M22.13、16。
3. 后台任务完成前删除并重用同键，旧结果不得覆盖新实例，见 M22.16。
4. GPU 回读、重试或软件回退不能混入正常硬件计时，见 M22.14。
5. 断点、主题和热更新让固定行高失效时，旧视图或完整挂载路径仍可用，见 M22.15、17。

---

## M22.13 · 普通 Rust 宿主的交互对照

**文件**　扩展 `R/apps/cli/tests/rust_views.rs`、`R/tools/check-rust-watch.ps1`。在 `R/apps/cli/tests/fixtures/rust/viewport/` 新增 `Interaction.rv`、`InteractionRow.rv`、`interaction.json`。新增 `R/tools/check-rust-window-runtime.py`。场景层负例放在 `U/crates/ruvis/tests/application.rs` 和 `U/crates/ruvis/src/desktop/access.rs`。

**输入和输出**　复用 `Static.rv`、`App.rv`、`Row.rv` 和 `../row/App.rv`。工具接收 `CLI --reference --output DIR`，输出 `identity.json`、`steps.jsonl` 和逐帧 PNG。每条记录包含步骤号、原始输入、站点与完整键、行与组件代次、角色、导航顺序、焦点与来源、捕获、编辑值与选区、事件序列、定时任务、偏移和裁剪范围。不可观察项用 Ruvis 专项补足。

- [ ] 新建 `native_window_reference`。给 [现有 100 ms 计时行](../../../apps/cli/tests/fixtures/rust/viewport/Row.rv)补前后焦点哨兵和禁用行。点击第 1 行、滚到末尾、等待 100 ms、返回。断言第 1 行 `ticks == 1`，其他行没有收到事件。再执行 `Down → 滚动 → Up`、`SpaceDown → 失焦 → SpaceUp` 及双向 Tab。
- [ ] 用现有测试副本运行负例，确认它只接受一个静态文字叶，不能冒充有交互的参考。用故意替换行键、抹除焦点及重复事件的三份记录验证对照工具能定位第一处不同。
- [ ] 在普通宿主冻结焦点行完全退出、焦点行被删除和同键重建三套独立预期。记录真实键盘、鼠标、命中、丢失捕获、窗口失焦、读屏操作及受控编辑两次拒绝。采集本地中文输入法预编辑、提交、撤销、重做和失焦再返回。保留真实与模拟两列。
- [ ] 执行 `cargo test -p ruvue-cli --locked --test rust_views native_window_reference -- --ignored --test-threads=1`。用 `RUVUE_NATIVE_FULL=1` 重放普通版，要求对照一致。分别核对 CLI 树、AccessKit 关系、旧节点动作和视口之外的可达性。记录两条路径共有的缺口。
- [ ] 提交交互夹具、比对工具和可复现的摘要。归档本机原图与二进制身份，不将运行产物加入 Git。

## M22.14 · 分离硬件回读与呈现计时

**文件**　扩展 `R/tools/check-rust-window.py`、`R/tools/rust-window.rs` 和 `R/tools/check-rust-window-runtime.py`。计时缺口分别落在 `U/crates/ruvis/src/ui.rs`、`desktop.rs`、`ui/gpu.rs` 以及 `U/crates/ruvis-gles/src/lib.rs`、`egl.rs`。回归放在 `U/crates/ruvis/tests/performance.rs` 和现有 `ui/gpu.rs` 硬件专项。

**输入和输出**　保留 `--repeat` 的离屏含义。拟增加 `--desktop-repeat 5`、`--angle-readback`、`--present-trace`。新参数默认关闭。`--angle-readback` 与计时轮互斥。逐帧输出 `frameId`、`attempt`、`top`、`renderer`、`fallback`、`gpuPartial`、`gpuBatches`、`gpuUploads`、`gpuAtlasBytes`、`damagePixels` 及时间区间。复用 `Stats` 的已有字段。

- [ ] 新建 `native_window_frame_accounting` 数据校验，要求帧一一配对，首帧单列，重试和回退可追溯。以旧输出验证缺少阶段会报缺测，构造回读混入、重复帧、不同滚动位置和软件回退记录，均须失败。
- [ ] 复算旧记录的 `median(presentMs - layoutMs - paintMs)`。普通与窗口路径分别为 1.875 和 6.609 ms，保留原始精度。归档文件不存在时用冻结工具复跑并标记新批次，不要求复跑精确复制旧时长。
- [ ] 用现有 `Scene::set_angle_readback(true)` 单独比较 GPU 全帧，复用软件 `frame` 的哈希、文字和几何检查。保存首差原图。读回开关关闭后再计时，禁止逐帧控制台输出，限量预分配，窗口结束后写出数据。
- [ ] 仅当需要时增加诊断计时，采用同一单调时钟，记录 `resizeMs`、`hookMs`、`beginMs`、`layoutMs`、`paintMs`、`flushMs`、`blitMs`、`notifyMs`、`swapMs`、`otherMs`。标明父子区间、提交分支和失败重试，断言时间顺序与区间不重叠。额外检查关闭诊断时不多发渲染、重绘或 GPU 同步。
- [ ] 按[硬件归因方案](../../m22-windowing.zh-CN.md#4-m2214-gpu-实窗归因与停止条件)分轮执行。核对 `--desktop-repeat 5` 确实启动每条路径五次。分别跑正常交换、可用时的局部提交、故障注入与恢复。仅对可复现瓶颈试验单一优化，使用同一组输入复验。
- [ ] 分开提交测量能力与有证据的改进。**暂停复审一**，报告各区间、失败帧、未解释时间、性能噪声、适用行类别与是否需要后端接口。

## M22.15 · 正常宿主内的定高展示行

**文件**　新建 `R/crates/ruvue-backend-ruvis/src/emit/native_window.inc`，由同目录 `development.rs` 接入 `runtime.inc`、`native_order.inc`、`desktop.inc`。复用 `R/crates/ruvue-runtime/src/native_view/lists.rs`。按需改 `U/crates/ruvis/src/ui/rows.rs` 和 `U/crates/ruvis/tests/application.rs`。回归放入 `R/apps/cli/tests/rust_views.rs`。

**输入和输出**　`Live::plan` 和 `RowChanges` 传入站点级挂载规划，`WindowMode::{Off, Audit, Trial}` 对应 `0|audit|1`。每个视口记录站点、当前修订、键路径与代次到 `u64` 的映射、最新内容及可见句柄。`windowRows`、`logicalRows`、`indexRebuilds`、`fullReason` 进入诊断。首批仅单行文字。

- [ ] 增加 `native_window_static` 和 `native_window_offset`，复用 `Static.rv`。断言万行普通路径仍全挂载，试验路径最多 11 行。对 25.5 前插后的偏移仍断言 25.5，万行中部 120001.5 反转后仍为 120001.5。先观察普通路径的行数超限和旧窗口实验偏移不同。
- [ ] 在 Ruvis 测试 `keyed_numeric_offset_and_failure`。需要时新增 `Scene::update_keyed_at_offset(&mut self, h: Handle, items: &[(u64, f32)]) -> Result<(), Error>`。旧 `update_keyed` 继续保持键锚定。验证范围缩小、空表、重复键、挂载回调在第 2 行失败、旧句柄及事件队列。先保证可回滚，再允许通过此路径提交。
- [ ] 在 `Live::sync_view` 的普通挂载前分出已预检的视口，`audit` 只输出原因。用 `Scene::keyed_list` 完成首次挂载。空视口必须可再次填满。保留逻辑行全量索引，以 `keyed_row` 刷新可见同键内容。纯滚动不调用整表 `plan`。布局后在输入和快照读取前同步句柄映射。
- [ ] 分别验证过期补丁、重复键、空视口、两块共存视口、宽度断点、主题切换、旧代次延迟到达和布局失败。原视图应可继续工作。测试失败须区别无效数据和合法但不可优化的形态。
- [ ] 运行 `cargo test -p ruvue-cli --locked --test rust_views native_window_ -- --ignored --test-threads=1` 和 `cargo test -p ruvis --features ui --locked --test application keyed_`。通过正常 CLI 与 Cargo 宿主检验，无测试入口替换。分仓提交。

## M22.16 · 按钮与任务的独立准入

**文件**　扩展 `R/crates/ruvue-backend-ruvis/src/emit/native_window.inc`、`runtime.inc` 和 `desktop.inc`，扩展 `R/apps/cli/tests/rust_views.rs` 与 M22.13 夹具。复核 `U/crates/ruvis/src/ui/input.rs`、`ui/edit.rs`、`desktop/access.rs` 及对应测试。

**输入和输出**　按 `(站点, 完整键路径, 行代次, 组件代次, 行内节点)` 关联逻辑目标，按当前挂载实例验证输入。新增 `--compare DIR` 读取 M22.13 冻结结果，逐步输出实际命中、事件、实例、截图和首差原因。

- [ ] 添加 `native_window_button_lifetime`，先确认静态版对 `Row.rv` 报告完整挂载。验证一次调度滚出后只回写一次，旧键删除后复用同值且到期结果为零。分别测试滚出前、有按键或捕获时、回到视口后发生任务更新。
- [ ] 为固定结构的按钮和文字子树复用已有监听、命中和语义生成。离场解绑物理监听，任务继续归原逻辑实例。下一次消息前完成句柄身份核对。对照同一物理点的旧按下与新行释放、连续 Tab、反向 Tab、禁用与失焦，不能产生第二次点击或跳到错误目标。
- [ ] 添加 `native_window_editor_fallback`。编辑器与相邻展示列表同时存在时，断言编辑列表 `fullReason == "editor"`，展示列表仍可窗口化。检查 `draft`、选区、撤销重做、拒绝和改写、IME 预编辑和提交、屏外返回以及焦点。添加跨行描述和浮层锚点负例。
- [ ] 运行 M22.15 的 `native_window_` 测试、`cargo test -p ruvis --features desktop,gles --locked desktop::access` 和实窗重放。比较屏幕外请求、重入、新旧语义 ID、标签与动作。软件画面、GPU 画面和焦点各自验收。无法等价时撤销该类别的试验资格，保留失败反例。
- [ ] 提交按类别的验证结果与安全退路。**暂停复审二**，给出展示行、按钮行、编辑器三项结论。没有通过的类别就不进入公开接入。

## M22.17 · 视图文档、开发与发布宿主

**文件**　`R/crates/ruvue-compiler/src/lib.rs`、`template.rs`、`tests/ir.rs`，`R/crates/ruvue-backend-ruvis/src/emit/development.rs`、`development.inc`、`native_window.inc`、`watch.inc`，`R/apps/cli/src/ruvis.rs`、`R/apps/cli/tests/rust_views.rs`、`R/tools/check-rust-view.py`、`R/tools/check-rust-watch.ps1`、`R/docs/native-views.md`。

**输入和输出**　经复审同意才接入无参数 `v-window`，仅允许 Rust 的独立滚动容器。文档节点增加 `windowRequested: bool`，按当前 `DEVELOPMENT_IR_VERSION` 递增版本，旧文档与宿主组合拒绝混用。`rustView.windowing` 说明状态、适用行类型、强制关闭和回退。显式标记与开关共同决定资格。

- [ ] 新增 `window_marker_contract`，先验当前编译器不支持该语法。正例用 `<div class="viewport" v-window>`，负例覆盖带值、重复、未知引擎、非容器、缺键及旧版文档。检查错误文件和位置。`cargo test -p ruvue-compiler --locked --test ir window_marker_contract`。
- [ ] 在编译器识别标记并下发数据，解码端检查版本和节点。`0` 始终完整挂载，`audit` 只评估，`1` 仅选择有标记且通过预检的站点。未指定开关时维持关闭，M22.18 单独决策。验证预览和 `prepared_host` 均编入一致的处理逻辑，生成 Rust 不随标记或 CSS 变化。
- [ ] 在 `native_window_document` 检查两类宿主和能力输出。给 `check-rust-view.py --cargo` 增加加减标记、行高 24→32→24、主题和改变布局使资格失效的序列。视图变动必须有可观察结果，Rust 编译和链接均为 0，函数体对照触发应用单元重建。
- [ ] 给 `check-rust-watch.ps1` 增加 `-Windowing`，在同一窗口保存无效文档、恢复、滚动、回退并再次启用。原状态和任务可验证，分别记录焦点和偏移。重启时用 `0` 验证关闭功能，再验证回退整套文档和旧宿主。
- [ ] 运行 `native_window_`、`check-rust-view.py --cargo`、`check-rust-watch.ps1 -Windowing` 与匹配 CLI 的 `capabilities --json`，逐项提交通过的宿主改动、诊断、回退说明和可运行样例。没有准入类别时提交阻断报告，跳过标记与协议变更。

## M22.18 · 发布判定与完整复审

**文件**　完善 `R/tools/check-rust-window-runtime.py`，新增 `R/docs/m22-windowing-review.zh-CN.md`，更新 `R/docs/m22-windowing.zh-CN.md` 和中英文路线图。原 M22.12 实验工具保留为独立对照。

**输入和输出**　工具拟支持 `--matrix --repeat 5 --angle DIR --output DIR`。按版本、配置、渲染器、规模、动作、轮次归档身份、原始帧、进程内存、故障和摘要。支持 `--validate DIR` 离线复核。

- [ ] 先用缺帧、少一对进程、任一硬件回退、单像素差、过期事件和未标记列表被窗口化的记录验证 `--validate` 会失败，未验证项目单列。独立检查统计程序不把读回、重试、进程启动和预热帧混入正常样本。
- [ ] 重跑[原统一验收](2026-12-19-rust-list-scaling.md#统一验收命令)，并补充下列候选指令。先跑无额外计时的普通列表，再交替跑冻结、关闭和显式开启三个版本。以相同原始输入比较，不补滚。复验旧压力批次、开发万行反转和 100 行带序号乱序。
- [ ] 分开运行启动、滚动、跳转、停滚、同键编辑、插删、反转、清空、重载和对象销毁。执行 20 轮万行重载，记录每轮存活组件、句柄、索引、内存和趋势。核对强制关闭与未标记应用的回归，异常保留后再独立复测。
- [ ] 逐项引用[设计中的验收表](../../m22-windowing.zh-CN.md#7-m2218-性能预算发布条件与证据)。报告控制变量、首个失败、未测条件和回退方式。分别决定静态行及按钮行可否开放，列明 GPU 是提速、持平、回归还是证据不足。保留普通列表默认语义。
- [ ] 提交架构与性能复审。**暂停复审三**，不启动 M23，不恢复 Rufluent。

## 候选验收命令

下列新选项随对应阶段实现。使用匹配宿主的 `RUVIS_PATH` 和可信的 `ANGLE_DIR`。冻结版与候选版分别在自己的 Ruvue 检出中执行，`M2213_REFERENCE` 指向上轮独立参考。冻结版不认识新标记，使用同一份未加标记的 M22.13 夹具。M22.17 后只在候选夹具加标记，用同一个候选宿主对比强制关闭与开启。`--compare` 和 `--matrix` 分别为子进程设置开关，报告实际路径。每次复跑使用新目录。

```powershell
cargo build -p ruvue-cli --locked
$cli = (Resolve-Path -LiteralPath target/debug/ruvue.exe).Path
python tools/check-rust-window-runtime.py $cli --reference --output target/m22/windowing/reference
python tools/check-rust-window.py $cli --desktop --desktop-repeat 5 --present-trace --angle $env:ANGLE_DIR --output target/m22/windowing/trace
python tools/check-rust-window.py $cli --repeat 0 --angle $env:ANGLE_DIR --angle-readback --output target/m22/windowing/readback
python tools/check-rust-window-runtime.py $cli --compare $env:M2213_REFERENCE --output target/m22/windowing/compare
python tools/check-rust-window-runtime.py $cli --matrix --repeat 5 --angle $env:ANGLE_DIR --output target/m22/windowing/matrix
python tools/check-rust-window-runtime.py --validate target/m22/windowing/matrix
```
