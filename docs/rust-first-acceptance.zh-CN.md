# Rust-first 阶段验收台账

对照[路线图第 7、8 节](rust-first.zh-CN.md)。本页按提交汇总分阶段验证记录。工具生成的原始日志留在本机，提交的时间轴统计可在仓库内复核。报告区分历史数据与当前版本重跑结果。未统一复跑的项目不能当作同一候选版本的最终验收。

## P0

| 里程碑 | 实际验证与证据 | 仍需区分的范围 |
| --- | --- | --- |
| M23.0 | [新建应用](m23-starter-review.zh-CN.md) 验证 `ruvue new` 默认原生，显式 TS/JS，Cargo 入口与开发宿主。`tools/check-rust-no-vm.py` 核对独立程序依赖、链接与运行 | 旧 crate 默认 feature 仍保留兼容性。不能从 CLI 本身是否链接 QuickJS 推断应用依赖 |
| M23.1 | [契约](m23-contract-review.zh-CN.md) 与工作台中的独立计数器、模型连续拒绝、撤销和重做 | 跨语言通道按已支持的值类型验收 |
| M23.2 | [生命周期](m23-lifecycle-review.zh-CN.md)、[引用](m23-reference-review.zh-CN.md)。关闭清理遇错仍完成父级与剩余脚本钩子，保留首错 | 同步回调返回错误的验证不涵盖异步拒绝与析构 panic |
| M23.3 | [跨包](m23-library-review.zh-CN.md) 及 `tools/check-rust-library.py`，覆盖声明包依赖、公开表、私有导入拒绝、模板与 CSS 修改 | 新增原生声明仍需重新构建 |
| M24.1～3 | [脚本适配](m24-mixed.zh-CN.md)。双向嵌套、键控重排、跨语言上下文、模板引用、异步恢复与取消使用同一 Rust 实例图。`tools/check-instance-identity.py` 两引擎分别记录 36、32 个快照和 16、14 次动作，两条退出路径最后均为空 | 同步形参转发仅证明调用已登记函数。原生 JS 同步迭代内的发射有编译诊断，已验证内联闭包、跨函数赋值、工厂返回对象及两种方向的混合 Cargo 入口。任意动态生成的 JS 函数仍不在验证范围内 |

## P1

| 里程碑 | 实际验证与证据 | 仍需区分的范围 |
| --- | --- | --- |
| M25.1～2 | [工作台](m25-workbench.zh-CN.md) 使用公开 Rust 组件。五种消费者各四档检查结构、事件和图像。包含两个计数器、输入、100 行列表及嵌套对话框 | 引擎间一致不证明与浏览器一致，实际读屏未测 |
| M25.3 | [十配置原始统计](m25-timeline-samples.json) 与 `tools/report-timeline-matrix.py`。300 次进程启动、10,000 次拖动，原生发布版 9.92 MiB，外部首帧中位 583.45 ms，空闲工作集中位 99.60 MiB。混合根未订阅拖动数据时，拖动中 VM 调用与 GPU 回读均为零 | Windows Intel ANGLE D3D11，保留同期负载记录。进程启动不等于清空操作系统磁盘缓存。旧脚本与混合路径有计数器离线和 GLES 实窗对照。16.67 ms 仅作交互排查线，尚无基于冻结波动确定的回归阈值 |
| M26 | [迁移与回退](rust-migration.zh-CN.md) 的 64 次记录含 5 个宿主键。视图编辑试验中 CSS、模板文字和改绑已注册方法没有编译或链接。Rust 函数重建组件包与宿主，依赖修改增加依赖包。`tools/check-rust-editor.py` 验证 Rust 源码映射及编辑操作 | [修复试验](m26-repair-trial.zh-CN.md) 只有试跑，缺独立人工和 AI 的配对样本。尚无跨模板重命名或完整 IDE 插件验收 |

## 保留项

[历史差异](rust-first.zh-CN.md#83-必须带入后续验收的已知差异)继续生效。单层对话框与 React 四档分别差 56732、212677、21223、87138 个像素。内层遮罩后原生回焦外层与浏览器落到主体的差异、浅色 2× 五帧不稳 59991 像素峰值 1、QuickJS Gallery 的 200 ms 中断都保留。Tooltip 旧样本重放 20 次各 27 步通过。此次未重启 Rufluent 联调或 M22.13～18，未把旧样本记作本轮复测。

## 本轮复核

- `e21e3bb` 的 CLI 实际运行 `python tools/check-rust-library.py <cli> --mixed` 成功。QuickJS 和 V8 均覆盖形参转发后即时读取父状态、普通回调执行一次，以及同步迭代回调的诊断。`2cacdca` 的旧脚本兼容矩阵共 578 步，不能代替当前版本的全部负例。
- `e0ca4bd` 新增默认选择与显式 native 的比较。`python tools/check-rust-no-vm.py <cli> <空目录>` 通过。test 和 build 各自使用同一路径的宿主，分别检查了 Cargo 的普通依赖、包含构建依赖的树、特性及 rustc 最终链接参数。重链接后运行三步输入和桌面冒烟，各记录 mount 0、unmount 0。强制纯原生加载混合依赖失败，QuickJS、V8 正对照各出现一次 create、mount 1、unmount 1。
- `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` 通过。`cargo test --workspace --locked` 197 项通过，39 项默认忽略。上轮纯核心 `cargo test --locked -p ruvue-runtime --no-default-features` 34 项通过，普通依赖无 Ruvis、QuickJS 或 V8。
- 按 `tools/report-timeline-matrix.py` 对保留的 10 组样本重新计算，逐配置核对验证文件和仓库统计，300 次启动和 10,000 次拖动结果一致。本次为离线复算，未更换计时对象。
- `612238d` 为原生模式新增 `RV9003`，三层混合链与旧脚本链测试通过。使用新 CLI 和上一轮缓存重跑无 VM 审计，实际命中 `Panel.rv` 第 11 行第 25 列。独立目标目录中的格式检查、严格 Clippy 和工作区测试通过，198 项通过，39 项默认忽略。
- 诊断改动前的 `e0ca4bd` 执行 `cargo test -p ruvue-cli --locked --no-fail-fast --tests -- --ignored --test-threads=1 --skip native_list_`。按测试名称与 39 项忽略清单比对，34 项真实宿主测试通过。另 5 项 `native_list_` 长列表专项未运行，继续保持窗口化路线暂停。
- `3903d93` 通过内联闭包和嵌套回调的 QuickJS/V8 完整混合矩阵。工作区 199 项通过、39 项默认忽略，格式及严格 Clippy 通过。另运行[计数器离线执行路径对照](m25-workbench.zh-CN.md)，九配置各 30 次，混合路径的额外耗时保留。
- `9d3d712` 的混合写入通知合并候选通过工作区 200 项测试、严格 Clippy、QuickJS 16 项和 V8 14 项契约、旧脚本 578 步及完整混合矩阵。[交错测量](m25-workbench.zh-CN.md#拆分计数器耗时与合并同批通知)覆盖 540 个进程，另以 18 个宿主复核 14 帧的元素、事件和画面哈希。旧版短进程的时间差记录保留。原始样本使用提交前的本机工作树，换行规范化后重跑两种引擎的契约均通过。

- `408951a` 和 `12ee775` 修正跨函数赋值、工厂返回对象、直接链式调用、动态键及通过形参调用方法时的同步读取。两种引擎初始均在 Pulse 第二步读到旧值。修正后五种写法各五步通过。最终候选执行完整 `tools/check-rust-library.py --mixed` 成功，严格 Clippy 通过，工作区 202 项通过、39 项默认忽略。
- `c278490` 将应用的 `behavior`、`requiresVm` 与 `vmSources` 统一到 CLI 结果。新建项目常规测试及单独运行的 `starter_engine_matrix` 通过，覆盖原生默认和 TS、JS 各两种引擎。
- `0fa5b0a` 加入[修复试验审核](m26-repair-trial.zh-CN.md)，两份试跑独立校验通过，作为配对数据时拒绝，五个修改证据的反例均拒绝。缺少独立参与者的有效配对样本。
- `9417e7d` 的计数器实窗探针保留旧脚本、混合和 Rust 原生路径。[开发版对照](m25-workbench.zh-CN.md#计数器-gles-实窗开发版对照)的 270 次启动与 18,360 次操作全部通过逐帧校验。保留混合路径启动较慢及旧脚本调度开销。

- [计数器发布版](m25-workbench.zh-CN.md#计数器-gles-实窗发布版对照)另测 270 次启动和 18,360 次操作。保留 TS 混合 QuickJS 的一次 16.8245 ms 超线记录。数据使用与开发版相同的冻结 CLI。
- [混合 Cargo 入口](m24-mixed.zh-CN.md#混合应用的-cargo-构建)覆盖四个工程，16 次桌面冒烟，12 次视图编辑无宿主重编译或链接。验证采用独立引擎特性，没有启用两个引擎。

## 混合 Cargo 接入后的复审

对应源码 `9bc157f`。测试运行在 Windows 本机，命令中的 CLI 为开发构建。准备工程、迁移、编辑器、旧脚本和身份测试使用独立拷贝 `mp1.exe`（SHA-256 前缀 `4888dd74276e`），纯 Rust 视图检查使用同源重新构建的 CLI（`eb254e961489`）。两份程序不主张二进制相同。

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked` | 格式和严格检查通过，202 项通过，39 项默认忽略 |
| `cargo test -p ruvue-cli --locked --no-fail-fast --tests -- --ignored --test-threads=1 --skip native_list_` | 按名称核对 34 项通过，余下 5 项均为暂停的长列表专项 |
| `cargo test --locked -p ruvue-runtime --no-default-features` 与同配置 `cargo tree --edges normal,build` | 34 项通过，依赖树未发现 Ruvis、QuickJS 或 V8 |
| 两个引擎分别执行 `--test contract` | QuickJS 16 项、独立 V8 工作区 14 项通过 |
| `tools/check-rust-view.py CLI --cargo` | 62 条检查记录。模板和 CSS 编辑没有重建宿主，Rust 函数变化重建 rust_counter |
| `tools/check-mixed-prepare.py CLI 新目录` | 两轮独立目录通过，第二轮加入 Cargo 实际适配器断言。四个工程每轮共 16 次启动 |
| `tools/check-rust-no-vm.py`、`tools/check-rust-migration.py` | 原生宿主链接和输入无 VM，双引擎正对照创建成功。迁移 64 次、5 个宿主键，回退成功。两项复用了各自的 Cargo 缓存 |
| `tools/check-script-compat.py`、`tools/check-instance-identity.py` | 旧脚本 578 步通过。两引擎按清空和活动退出分别匹配 36/32 个快照、16/14 次动作 |
| `tools/check-rust-editor.py` | 内联与外部源码的补全、跳转、三处重命名、格式化和 Cargo 检查通过。保留 rust-analyzer 临时路径监听警告 |

混合组件矩阵、应用工作台、计数器与时间轴性能仍按各自上述版本记录。尚无独立人工与 AI 配对数据或真实屏幕阅读器播报结果。

### M26 Windows 外部 UI Automation

Windows 上使用 PowerShell 7 在仓库根运行。CLI 开发宿主使用源码目录，以下命令从 Cargo 锁中定位本轮 Ruvis，避免使用相邻仓库的其他版本。输出目录必须不存在。

```powershell
cargo build --locked -p ruvue-cli
$platform = (rustc -vV | Select-String '^host: ').Line.Substring(6)
$metadata = cargo metadata --locked --format-version 1 --filter-platform $platform | ConvertFrom-Json
$renderer = ($metadata.packages | Where-Object name -eq ruvis).manifest_path
python tools/check-workbench-uia.py $cli $out --ruvis-path (Split-Path $renderer)
```

测试仅查询本次启动的进程。纯 Rust 及 TS、JS 分别使用 QuickJS、V8 的四种组合均检查 Add A、标签、只读与禁用状态、两层模态窗口、作用域内可见节点、关闭后焦点、接受 Alpha 并连续拒绝 Beta 和 Gamma。拒绝必须更新两次计数并保持 Alpha。每种配置保存构建信息及 `uia.json`。

- 原 Ruvis `208a6ae` 在输入框已聚焦时五组均失败，每组 31 条记录中 3 次 SetValue 未送达。选区动作不能替代编辑器写入。
- 独立分支 `codex/uia-value` 的 `d0f28da` 在 AccessKit 路由完整文本替换，使用受控编辑器检查点。Ruvis desktop、gles 测试 289 项通过、24 项默认忽略，严格全目标 Clippy 通过。拒绝密码、只读、禁用、隐藏及组字中的请求。覆盖单步撤销、多行换行归一化和失焦目标写入。
- 远端检出与隔离副本分别完成 5 × 31 条记录，无失败。工作区与三个示例锁均指向同一提交。Ruvue 格式、严格 Clippy 通过，工作区 202 项通过、39 项默认忽略。该测试没有录制屏幕阅读器语音。

### M26 无相邻渲染器仓库的开发宿主

在没有同级 Ruvis、未设置 `RUVIS_PATH` 的工作树中复现旧 CLI 构建工作台时报 RV0001。新 CLI 按宿主平台从自身工作区执行锁定的 Cargo 元数据查询，不修改消费方的锁。已验证显式配置错误不回退。宿主路径选择仍优先使用已有配置和相邻仓库。首次解析依赖可能需要联网，测试机器已有当前平台的缓存。

同条件下重跑 `tools/check-workbench-uia.py` 五组各 31 条记录通过。`tools/check-rust-view.py CLI --cargo` 共 62 条记录，独立 Cargo 冷构建记录 161 个编译单元，模板、CSS 编辑各零个，函数体修改只重建 rust_counter。目标平台查询单列。格式和严格 Clippy 通过，工作区 203 项通过、39 项默认忽略。

### 1540f10 依赖切换后复验

Windows 上使用 Ruvis Git 检出 `d0f28da`。CLI 的源码与 1540f10 相同。主矩阵使用提交前冻结的二进制 SHA-256 前缀 `BC6A9C916E99`，绘图专项用提交后重新构建的 `CB45D17B20A9`。下表路径相对 `tools/`，涉及输出目录的命令使用各自的新目录。开发宿主允许复用 Cargo 缓存，迁移、无 VM 两组使用各自的专用缓存。

| 复验 | 本轮结果 |
| --- | --- |
| 纯核心关闭默认特性、两个引擎分别跑 contract | 核心 34 项，普通和构建依赖均未发现 Ruvis、QuickJS、V8。QuickJS 16 项，V8 14 项 |
| `check-rust-no-vm.py`、`check-rust-migration.py` | test 和 build 原生链接、输入、退出无 VM。两引擎正对照通过。64 次迁移场景，5 个宿主键，回退通过 |
| `check-instance-identity.py`、`check-script-compat.py` | 两引擎各覆盖清空和活动退出，36/32 个快照、16/14 次动作。旧脚本 578 步通过 |
| `check-rust-library.py` 分别不带选项、带 `--mixed`、带 `--parity` | 公开导入、别名、私有依赖和导入负例通过，原生四档各 38 步。跨包改文字或 CSS 零编译、零链接。改脚本重建 real_kit 和宿主。双引擎同步回调、双向嵌套及异步通过。输入框对照 100 张截图一致 |
| `check-mixed-prepare.py`、`check-rust-editor.py` | 四工程 16 次启动，12 次视图变更零编译、零链接。内联和外部脚本通过补全、定义、重命名、格式及 Cargo 检查。保留两次 rust-analyzer 临时路径监听警告 |
| `check-rust-workbench.py` 默认与 `--timeline` | 各 20 组，工作台 1860 步 120 图、时间轴 1200 步 180 图。按主题和倍率与原生行为、结构及 PNG 对照通过。五配置浅色 1× 各 207 条追踪，连续拖动各 100 次，每次 3 项补丁共 144～145 字节，无列表快照与 VM 调用 |
| `check-rust-graphics.py --gles` | 离线 96 个精确裁区、12 个动画宽度通过。Intel UHD Graphics，ANGLE D3D11，实窗 paths=2、readback=0、uploads=29192，Drawing bitmap=0，Canvas 直接路径。硬件调用记录未做屏幕像素比较 |

没有把以前的独立宿主 34 项和实窗大样本分位数计入本版本复测。实际读屏与独立人工、AI 配对修复仍缺数据。M22.13～18 和 Rufluent 联调保持暂停。

### 589b38f 事件调用链边界和架构复审

见[架构与性能复审](rust-first-architecture-review.zh-CN.md)和[嵌套额度专项](m24-mixed.zh-CN.md#嵌套事件的预算边界)。Ruvis 固定为 `d0f28da`，M22.13～18 与 Rufluent 联调未恢复。

- `cargo fmt --all --check`、严格工作区 Clippy 和锁定工作区测试通过，204 项通过，39 项默认忽略。关闭默认特性的运行时共 35 项通过。复现旧逻辑允许一次输入发出 1026 项。新逻辑保留 1024 项边界，并核对耗尽后独立模型编辑可以触发监听器。
- 完整 `tools/check-rust-library.py CLI --mixed` 通过，包含双引擎各自对照 1024 和 1025 项、同步可见性、超时、取消、模型、上下文、动态订阅及桥接。运行前段与独立模型编辑重置修正有时间重叠。修正后另用相同嵌套用例独立重跑两个引擎，四项符合期望。
- `cargo test -p ruvue-cli --locked --no-fail-fast --tests -- --ignored --test-threads=1 --skip native_list_` 在本轮修改期间运行，34 项通过，逐项比对上一轮名称一致。五个跳过项仍在暂停范围。本次记录不将跨修改期间的运行当作固定发布二进制结果。
- 固定修正后的源码重建 Windows UI Automation 五份工作台。每份 31 条，逐条比较与修正前 `1540f10` 对应记录完全一致，包括焦点、写入结果和两次拒绝计数。没有真实读屏结论。

### 固定 589b38f 运行时代码复验

- 后续改动仅涉及工具和文档。按上一节命令串行重跑宿主，589-hosts.log 中 34 项全部通过，与 f5-hosts.log 的测试名称逐项一致。仍跳过暂停范围内五项。
- check-rust-no-vm.py 在 589-nvm 独立缓存验证原生 test 和 build 无 VM，混合对照能检测到引擎。
- check-rust-edits.py 在 589-edits 和 589-edits-alone 各运行一次。并行期间 CSS、模板文字、事件改绑分别耗时 6193、7605、2371 ms，单独运行分别为 1365、1357、1360 ms，两次均无 Rust 编译或链接。单独运行首次准备有构建，改函数体重建 edit_kit 和宿主，修改依赖追加 edit_math，两次最终链接分别 597、589 ms。以上确认耗时含 prepare、check、test，不能代表帧延迟或稳定分位数。
- [修复试验](m26-repair-trial.zh-CN.md)已补时间与原始输出核验，协议第二版试跑通过，已知答案不计正式配对。[读屏记录](m26-reader.zh-CN.md)五种宿主共 40 项待听测。

### M26 编辑中刷新与磁盘监听

用 `python tools/check-rust-editor.py <CLI>` 对内联和外部 Rust 各启动一个 rust-analyzer 1.100.1。每个会话在保存前用 didChange 应用三处 count → total，补全中只保留新字段，定义位置映射回两种原文均为 total。随后引入同目录 disk.rs，将其定义从第 1 行移至第 3 行，仅写磁盘，不发送文件变动通知。两个会话的定义跳转均更新至第 3 行，格式化幂等和 CLI 检查通过。两次初始化仍各有一条 notify 路径警告，预生成 Cargo.lock 也可复现。证据仅覆盖已存在的同目录模块，不推断所有路径都能被监听。

### 固定源码的 M24 全量混合组件复验

在 `9ac913d` 的干净工作树执行 `cargo build --locked -p ruvue-cli` 和 `python tools/check-rust-library.py <CLI> --mixed`，运行时代码与 `589b38f` 相同。CLI SHA256 为 `CB45D17B20A999EF4FC93CAD66196D703DA20D1762E7864CC850EF9AA2131177`。本轮 post589.log 与前次 budget24.log 各 113 行，按序核对仅 8 行 Bridge timing 的末两列计时不同。QuickJS 和 V8 的嵌套事件 1024/1025 边界以及四组脚本桥接均通过。本次完整运行期间没有改动运行时代码。

## M26 中文 Windows 讲述人复测

[逐项听测记录和产物哈希](m26-reader-results.json)覆盖纯 Rust、TypeScript 和 JavaScript 各自配 QuickJS 或 V8 共五种配置。讲述人 10.0.19041.4522，中文默认设置。每组 8 项，共 40 项通过，未测、部分和失败均为 0。听测者先报告纯 Rust 输入回声与按钮名称，再分组确认具体播报。其余四组由听测者逐组确认与纯 Rust 一致。记录为听测摘要，未录音。早期反馈中的待确认内容由后续复听补齐。

测试由 UIA 定位起点，随后按键间隔约 5 秒。首次纯 Rust 输入重放因前台保护未发键，恢复前台后完成。JavaScript + QuickJS 首次按名称定位到非编辑节点，改为按 Edit 角色定位。该组和 TypeScript + V8 在 Done 处丢失前台，停止按键，重新聚焦 Done 后继续 Tab 和两次 Escape，听测者确认两段。两组均不计作无中断连续运行。其余配置未发现该中断。仅覆盖本次工作台、语音环境和操作序列。

可用 `python tools/workbench-reader.py <原工作台构建目录> docs/m26-reader-results.json` 核对五份程序及视图指纹与记录完整性。该命令不重现语音。

## M26 正式修复对照

[独立配对](m26-repair-trial.zh-CN.md)已完成。人工第四次、独立 AI 第一次修复通过。两场均通过审计，源文件终态一致。此前的待测说明记录当时状态，五轮预演不计入正式样本。当前结论保留各阶段的版本边界和历史差异。
