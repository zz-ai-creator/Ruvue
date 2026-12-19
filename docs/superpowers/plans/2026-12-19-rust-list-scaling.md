# Rust 组件长列表优化实施计划 · M22.7～M22.12

> **执行方式**　后续获准实施时，用 `superpowers:executing-plans` 按勾选项逐段推进。已完成 M22.12 并暂停，见[万行窗口化与架构性能复审](../../m22-scaling-review.zh-CN.md)。定高窗口化只在测试宿主启用。前序结果见[布局与可见区复审](../../m22-viewport-review.zh-CN.md)与[批量重排复审](../../m22-reorder-review.zh-CN.md)。

**目标**　让稳定键的移动保留原生控件，减少无关布局与视口外的工作，用可回放的数据决定哪些优化可以默认开启。

**架构**　Ruvue 管理逻辑身份、投影和目标顺序，Ruvis 管理场景树、测量、裁剪和输入。先做顺序更新，再从剩余工作中选择缓存与可见区优化。普通列表保持完整的逻辑实例。

**技术栈**　原生 Rust 组件、Ruvis、Taffy 0.16.1、Cargo、Python、Windows 实窗。

**设计依据**　[方案与验收目标](../../m22-scaling.zh-CN.md)与 [M22.6 复审](../../m22-final-review.zh-CN.md)。文中新增接口和命令均为拟议设计。

## 全局约束

- 固定 Ruvue `d233443` 和 Ruvis `8375f75` 作原版。保存两仓完整 SHA、工具链、配置、输入、实际宿主哈希、主题、倍率、窗口大小及每轮原始数据。
- 只用 `behavior=rust`、`engine=native`、`requiresVm=false` 作为主验收。保留普通 `Vec<T>` 和现有模板。模板与 CSS 热编辑不得编译或链接 Rust。保留 QuickJS 执行预算、历史中断与严格像素失败，不恢复 Rufluent 联调。
- 下文 `R/` 表示 Ruvue 仓库根，`U/` 表示 Ruvis 仓库根。先用独立检出和 `RUVIS_PATH` 验证候选。不得编辑 Cargo 下载缓存。依赖更新须使用可取得的已验证提交，单独核对 `R/crates/ruvue/Cargo.toml`、根锁和实际依赖它的示例锁。后端尚无所需接口时保持原实现。
- 每项先补能区分新旧行为的用例，记录失败，完成后单独复跑并审查差异。两仓按职责分开提交。验收未过时不默认启用。下列测试名均指拟新增用例。

## 复审重点

1. 可见编辑行调序时，原行的焦点、选区和撤销栈不能转给新位置上的另一行。
2. 同批删除、重新插入相同业务键时，旧事件和迟到任务不得写入新实例。
3. 两个重叠元素边界相同，只改变顺序也应更新像素、命中和无障碍顺序。
4. 文字相同但宽度、字体或换行策略改变时，旧基线与换行结果必须失效。
5. 子树上一帧可见、本帧被裁剪、屏外发生更新、随后滚回时，画面和输入只能使用最新状态。

## 文件与接口分工

| 位置 | 职责 |
| --- | --- |
| `R/crates/ruvue-runtime/src/native_view.rs`、`native_view/lists.rs` | 复用行键路径、代次、差量校验和发布顺序，第一批保持格式 |
| `R/crates/ruvue-backend-ruvis/src/emit/runtime.inc`、`development.rs` | `Live::sync_view`、`reconcile_order`、结构变化分类和 `SyncProfile`。核对生成的预览与 Cargo 宿主 |
| `R/apps/cli/src/ruvis_preview.inc`、`R/tools/check-rust-updates.py` | 采集计数、保存原始样本、比较正确性和耗时 |
| `U/crates/ruvis/src/ui.rs`、`ui/paint.rs`、`ui/flow.rs`、`ui/scroll.rs` | 场景顺序、布局轮次、文本度量、显示列表及滚动范围 |
| `U/crates/ruvis/src/ui/input.rs`、`desktop/access.rs` | 复核命中、遍历和语义顺序。仅当测试证明原路由有缺口时修改 |

### M22.7　固定成本与行为基线

- [x] 在 `R/apps/cli/tests/rust_views.rs` 增加 `native_list_trace_partitions_work`。复制 `examples/rust-tasks` 到测试临时目录，沿用现有千行注入。保留带序号版本，另建只去掉 `{{ index + 1 }}. ` 的对照。两者按各自基准校验行名、顺序和事件。要求结构变化有独立计数。先执行下方单项命令，确认原始统计缺失。
- [x] 在 `U/crates/ruvis/tests/performance.rs` 增加 `layout_breakdown_is_observational`。相同场景开启和关闭诊断，像素、事件和命中完全一致。计数能区分两次请求同一文本与两次真实整形。开启 `Scene::trace` 的正确性用例检查记录序号连续。测时轮关闭详细事件队列。
- [x] 在现有 `Stats` 与 `SyncProfile` 增加分项，随 `Preview::action_trace` 按步输出。计数用整数，时间用毫秒。`mounted`、`disposed` 表示真实句柄变化，`moved` 按剔除增删后的同父旧句柄序号变化计数，`reorderedParents` 只数实际提交。`layoutPasses`、`collected`、`culledRoots` 分别统计计算轮次、收集访问和裁剪根。`metricHits`、`metricMisses`、`metricBypasses`、`metricEvictions` 分列。另记 `shapeCalls` 统计真实文字整形。拆分布局计算、绕排、滚动、收集、弹层与交互校正。文字回调时间仍归入布局计算，避免重复加总。
- [x] 在 `R/tools/check-rust-updates.py` 补充 `--scaling --repeat 5`。对 1、10、50、100、1,000 行分别测输入、切换、尾插、头插、中删、相邻交换、首尾旋转、反转和固定种子洗牌。每轮每种动作采 10 次，连续输入与退格采 100 次。每次增删后还原行数，还原操作单独记录。洗牌用种子 22 生成一次并保存索引序列。对无变化的排列标明无操作。正确性轮输出元素、事件、每步像素哈希和首个差异原图，计时轮输出逐步原始值。对相同动作分组算中位数与最近秩 P95，草稿增加提示首次出现和最后消失两个分组。
- [x] 原版用原脚本和冻结宿主留档，新增夹具也在可兼容的原版上独立执行。候选保留原顺序算法、缓存关闭、裁剪关闭的测试入口，逐项启用。`RUVUE_NATIVE_FULL=1` 另作逻辑正确性对照。各轮轮换顺序，保持同机同构建。确认既有 1,184 步、10 步与 48 条编辑轨迹无新差异后，冻结阈值并提交测量工具和基线。

### M22.8　同父批量重排

- [x] 在 `U/crates/ruvis/tests/scene.rs` 先写 `reorder_is_atomic_and_keeps_handles` 与 `reorder_updates_overlap_and_hit`。原先缺少接口。测试固定首尾、三行反转、重复提交、空列表、漏项、重复项、跨父、跨场景和失效句柄。错误前后的顺序、事件、焦点和损伤相同。两块完全重叠且同层级的色块交换后，最上层像素和点击目标同步改变。
- [x] 给 `Scene` 增加 `pub fn reorder_children(&mut self, parent: Handle, order: &[Handle]) -> Result<(), Error>`。验证完整排列并排除自管列表与独立浮层，失败不写入。无变化时直接返回。变化时调用一次 `set_children`，标记布局失效，并保证旧新重叠区域和外溢绘制失效。第一版允许保守扩大损伤，记录实际面积。不要逐个移除再追加。执行 `cargo test -p ruvis --features ui --test scene reorder_`。
- [x] 在 `R/apps/cli/tests/rust_views.rs` 增加 `native_list_reorder_keeps_identity`，使用 `R/apps/cli/tests/fixtures/rust/row`、`nested` 和 `examples/rust-jobs`。编辑 A 后通过受管定时器触发换序，避开按钮点击主动移焦，再撤销、重做。验证可见行的焦点、选区、Tab、点击、同名任务回写、同键删除重建及过期事件。原宿主应能捕获反转时的句柄销毁。
- [x] 在 `Live::reconcile_order` 前按实际父句柄建立新旧子序列。使用完整 `Key`、父路径和代次验证，固定兄弟一并参与。可复用性与 `flat_index` 的局部求值条件分开判断。特殊分支只提供部分子项时不得将其当作全部兄弟。先完成所有父节点预检，后提交，未通过者写入前选择旧路径并计入 `fullReasons`。出现无效输入不能静默回退。重新生成导航、监听、行索引和依赖位置的样式。
- [x] 纯排列通过后再补混合增删，检查实际销毁与新增只覆盖退出及进入的子树。对照同父、同代次、单根行的 1,000 行反转，要求 `mounted=disposed=0`、`reorderedParents=1`，重复提交为零。额外检查 `U/crates/ruvis/src/desktop/access.rs` 的同层兄弟顺序。分别提交后暂停，报告两组序号对照的测量数、布局、文本和内存。

### M22.9　布局失效与文字度量

实测未改内容和约束时，1,100 个不同文字叶往返重排的整形数均为零。沿用已有缓存，条件分支中的每叶缓存与 8 MiB 预算没有启用。

- [x] 在 `U/crates/ruvis/tests/performance.rs` 补充 `scene.rs` 中已有的 `intrinsic_text_cache` 覆盖，新增 `unchanged_metrics_survive_parent_reorder` 和 `metrics_match_after_constraint_changes`。1,000 行无序号反转后不应为原约束下完全未变的叶重新整形。分别改变宽度、长短文字、字号、字重、字体族、行高、折行、截断与方向，比较干净场景的尺寸、首末基线、换行和像素。再测颜色单改、图片加载、显式高度与自动拉伸切换、1×→1.25×→2×。
- [x] 对照 M22.8 数据选路径。若同一输入反复重新整形，在 `U/crates/ruvis/src/ui/paint.rs` 的 `Fonts::leaf_metrics` 外优先试验节点最近一次度量。复用原缓存的可缓存条件，排除行内片段和浮动绕排。每叶至多一项，使用节点修订、有效宽度、字体环境代次校验，值只含尺寸和首末基线。按窗口设置 8 MiB 额外预算，计入索引和保留容量，超限走原路径，删除时释放。用超过 1,024 个不同字符串的往返序列检验驱逐。
- [x] 若时间集中在无关布局，先用 `ui.rs` 的 `Scene::apply`、`resolve_layout` 和 `ui/flow.rs` 定位重复置脏的写入或额外计算轮次。纯绘制变化只失效绘制。父约束、内容固有尺寸及绕排依赖变化仍向上失效。候选路径分别测量，已经足够快的分支不另建缓存。
- [x] 执行 `cargo test -p ruvis --features ui --test performance` 和配对测试。检查缓存关闭与开启逐帧一致，单行切换仍仅求值 1 行、规划 6 个行内节点，草稿列表求值、编码与行内规划均为 0。分别提交有收益且通过正确性测试的路径或记录跳过依据。

### M22.10　可见区裁剪与滚动

- [x] 在 `R/apps/cli/tests/rust_views.rs` 增加 `native_list_viewport`，新建 `R/apps/cli/tests/fixtures/rust/viewport/App.rv`、`Row.rv` 和 `test.json`。独立纵向视口高 240 逻辑像素、行高 24、无行间隙和压缩。固定 1,000 行，滚动到 0、1、24、末端、返回顶部。另测嵌套滚动、宽度变化和视口缩放。屏外更新行内容和计时，返回后检查值、句柄和任务次数。原 `rust-tasks` 保持不变。
- [x] 在 `U/crates/ruvis/tests/scene.rs` 增加 `clipped_subtree_reentry_matches_full_collection`。比较每步的 `display_list`、`layout_bounds`、`bounds`、命中、Tab、指针捕获、滚动范围、旧新损伤覆盖及像素。增加 `overflow:visible`、变换、阴影、焦点外描边、挂靠弹层和隐藏恢复反例。原始实现预期收集访问数仍随深度增长。
- [x] 在 `Scene::collect` 中只对可证明的空硬裁剪分支跳过后代。首次退出正常处理清理，后续保持空裁剪时才跳过。结构、可见性及安全条件变化使判定失效。检查父级显示列表区间、焦点恢复和锚点清理。无法保证语义等价时完整收集。第一版允许访问全部行根，不承诺成本只与可见行数成正比。
- [x] 执行视口单项测试和桌面无障碍测试。稳定滚动时，安全且连续两帧被完全裁剪的行，内部后代访问为零。比较 CPU 局部绘制和完整重绘，另测真实窗口缩放与滚动。提交裁剪与复验记录后暂停。用 1,000 行和 10,000 行同尺寸视口判断是否需要下一项。

### M22.11　窗口化实验的进入条件

- [x] 先确认主要成本来自屏外场景节点。若主要成本在读取完整 `Vec`、求值或传输，记录该成本并跳过。确认后检查 10,000 行稳定滚动 P95 是否超过 1,000 行的两倍，或首次挂载、常驻内存是否超过预先约定的应用预算。至少一项超限才进入实验。未设应用预算时只用滚动条件。
- [x] 若进入，在 `R/apps/cli/tests/fixtures/rust/viewport` 增加独立的 `Static.rv` 和 `static.json`，只含固定高度的无交互展示行。用同一逻辑数据验证全量挂载与窗口化实验。无行、恰满、首尾部分可见、首行前插、锚点删除、乱序与停止滚动均有断言。先确认基线的存活场景行数超出窗口上界。
- [x] 仅在测试宿主通过 `Scene::keyed_list`、`update_keyed`、`keyed_row` 验证可行性。将业务键路径及代次映射到窗口内唯一的 `u64`，保留可见行并显式刷新同键内容。映射只保留活动数据，拒绝重复键。保留顶部仍存在的键和行内偏移，锚点删除时遵循原版滚动偏移夹取规则。不要把回收场景行解释为业务卸载。
- [x] 视口 240、行高 24 时，完整可见 10 行，分数滚动时最多 11 行。独立统计数据行、逻辑实例、场景行、首次挂载、峰值与回收后内存。顶部锚点、可见静态文字语义和逐帧画面需与对应参考一致。提交实验结论。没有证明可编辑行的焦点、输入法和无障碍行为前，保持实验隔离。

**实验结论。** 滚动 P95 达到进入条件。初次挂载 10,000 个 Rust 行实例，窗口化仅挂载 10 个场景行，部分行可见时最多 11 个。发布构建下万行小步滚动 P95 由 6.701 ms 降至 0.123 ms，首帧后进程私有内存中位数由 99.82 MiB 降至 44.23 MiB。普通列表使用数值偏移，实验保留顶部键和行内偏移。只在独立测试宿主验证，不改变普通组件。

### M22.12　完整复审与停止

- [x] 按统一命令重跑两仓测试，原版与候选用相同输入、同构建配对。分别报告开发和发布配置，若没有发布宿主则列出未覆盖项。用真实原生窗口校验编辑、键盘、滚动、缩放、热更新和后台唤醒。GPU 需要独立的硬件和回退记录。
- [x] 将原始结果保存在 `target/m22/scaling/`。新增 `R/docs/m22-scaling-review.zh-CN.md`，逐项列出行为差异、P50、P95、挂载与销毁、真实整形、布局轮次、收集量、绘制、内存及热更新次数。阈值按[验收与停止条件](../../m22-scaling.zh-CN.md#四验收与停止条件)。若出现性能退化，至少在两次独立配对运行中确认，再决定是否保留默认路径。正确性失败立即阻断。
- [x] 复核每个优化独立关闭后的恢复结果。提交复审记录并暂停，后续阶段另行决定。

## 统一验收命令

以下在相应仓库根目录运行。`native_list_` 为新增真实宿主测试的统一前缀，`--scaling` 运行规模矩阵。冻结对照的两项环境变量指向 M22.8 的 CLI 和 Ruvis 检出目录，详见[复现步骤](../../m22-viewport-review.zh-CN.md#7-复现)。指定 `RUVIS_PATH` 为对应的已核对检出目录，预览与 Cargo 必须验证实际使用的 Ruvis 修订。命令采用默认 Cargo 输出目录。

```powershell
# Ruvis
cargo fmt --all --check
cargo test -p ruvis --features desktop,gles --locked
cargo clippy -p ruvis --features desktop,gles --all-targets --locked -- -D warnings

# Ruvue
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test -p ruvue-cli --locked --test rust_views native_list_ -- --ignored --test-threads=1
cargo test -p ruvue-cli --locked -- --ignored --test-threads=1
cargo build -p ruvue-cli --locked
$cli = (Resolve-Path -LiteralPath target/debug/ruvue.exe).Path
python tools/check-rust-updates.py $cli --compare --repeat 3
python tools/check-rust-updates.py $cli --stress --repeat 3
python tools/check-rust-updates.py $cli --lifetime
python tools/check-rust-updates.py $cli --scaling --repeat 5
python tools/check-rust-viewport.py $cli --frozen $env:M228_CLI --frozen-ruvis $env:M228_RUVIS --repeat 3
python tools/check-rust-viewport.py $cli --sizes small clear --repeat 5
python tools/check-rust-view.py $cli --cargo
python tools/check-rust-window.py $cli --output target/m22/scaling/window --repeat 5 --desktop
.\tools\check-rust-watch.ps1 -Binary $cli -Viewport
.\tools\check-rust-watch.ps1 -Binary $cli -Editing
.\tools\check-rust-watch.ps1 -Binary $cli -Jobs
.\tools\check-rust-watch.ps1 -Binary $cli -Components
```

既有全量对照、执行轨迹和热更新断言须保持通过。首轮协议变化造成的冷构建另计。模板与 CSS 分别修改，要求结果实际变化，预热后的编译单元数和链接次数均为零。再修改 Rust 函数体验证能检测到重新编译。
