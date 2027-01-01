# BR7–BR8 三仓研发构建基线

本次只测框架研发。未更改发布方式或核心实现。三个独立工作树沿用 BR0–BR6 的 codex/br06，Ruvis 721936f、Ruvue 8fee54dd、Rufluent 7405ed3。测量对象是索引导出的已提交源码，排除各 main 工作树的未提交改动。

## 复现

使用 Windows x64、VS 2022 x64 Native Tools、Rust 1.100.1 MSVC、Python 3.12，禁用 RuCache，使用本地 BR06 同版 Skia SDK。保留系统默认 Cargo 目录。按如下顺序在 tools/br78 执行。需要同级 Ruvis-br06、Ruvue-br06、Rufluent-br06 能读取 graph.json 固定的三个提交，复现时使用临时 Git 索引。target/br78 必须不存在，脚本不删除旧数据。

```powershell
$env:RU_CACHE='off'
python lab.py
python audit.py
python align.py
python prep.py
python series.py warm warm vis core button html rt css template
python variants.py
python generated.py
python surface.py
python text_probe.py
python export.py
python verify.py
```

复现脚本已改为每轮计时后同步采集生成文件摘要。仅使用第 2 轮开始的快照。原始测量中采集器在 RButton 第 1 轮结束后接入，第 1 条跨越下一轮准备，已排除。主计时与采样独立。

首次联编返回 E0425，Rufluent 固定的 Ruvue 721f84f9、Ruvis 2d6b4f7 与此次快照不同。测量副本中仅将 RAccordionPanel、RCarouselSlider、RNavSubItemGroup、RToast、RTree 和 picker.rs 的 ruvue_runtime::app::WebElement 替换成 ruvue_runtime::web::Element。未写回任何产品文件。原始失败、修正重试和依赖预热不计冷构建，本报告只给热增量数据。

## BR7 依赖与代码所有权

graph.json 来自 Windows 目标 cargo metadata --offline --locked，列出各 workspace 目标、依赖类型、锁文件摘要和解析特性。Ruvis 显式开启 desktop。节点数包括开发依赖和构建依赖，不能直接当成一次构建的 rustc 次数。

| 工作区 | 包数 | 解析节点数 | 目标 |
|---|---:|---:|---|
| Ruvis | 4 | 111 | 52 个集成测试，29 个示例，3 个库，1 个二进制，1 个构建脚本 |
| Ruvue | 10 | 204 | 28 个集成测试，8 个示例，9 个库，3 个二进制，1 个构建脚本 |
| Rufluent | 65 | 188 | 1 个集成测试，2 个 Cargo 示例，1 个库，64 个二进制 |

- Ruvis 独立根 dev.debug=0。Ruvue 编译 vendor/ruvis，两个 crates 的 Git 树均为 83a0ac027cc2d0158cf9b249c4ca42986805a1fb。独立 Ruvis 的 profile 不会传给外层工作区。连续修改只改消费端实际编译的快照，集成测试探针同时修改两个隔离副本。
- Ruvue 门面依赖 Ruvis 和 ruvue-runtime。Runtime 依赖 ruvue-web、ruvue-view。元素行为分布于编译器、后端、Runtime 和 Ruvis，没有独立的内置组件 crate。此处选用后端 style.rs 的 button 默认样式分支，作用于 CLI 生成阶段。ruvue-cli 正常依赖 build、backend、compiler、parser、web，Runtime 仅列为开发依赖。
- Rufluent 公共 Rust 和 260 项组件注册共用一个库。lib.rs 通过 include! 引入 ruvue-generated/views.rs。示例同时依赖 rufluent 与 ruvue。RButton、RBreadcrumbButton、RCompoundButton、RMenuButton、RToolbarButton 直接引用 button.css。
- ruvue-compiler/src/rust/composition.rs 的 identify_module 用包身份和路径确定视图身份，再纳入模块源码生成工厂符号，避免过期实现。任何减少下游重编的原型都需要保留过期工厂检测。开发模式 prepared! 引入 app.rs，再按 debug_assertions 选 dynamic.rs。这里的 dynamic 指运行时视图，本次 Rust 仍然按默认方式链接。
- variants.json 记录本次主序列的同名 rlib 多变体。Cargo 指纹中的 path 是哈希值。Ruvis 两份 rlib 的 features、profile 相同，path 和直接依赖的指纹不同。不能据此认定二进制相同或直接删掉其中一份。一次组合构建 CLI 与门面后再单独构建 CLI，也产生了不同的编译器依赖集合。

## BR8 测量口径

- 每轮写入不同常量的 std::hint::black_box，保持接口不变。vis 改 Canvas2D::new，rt 改 Worker::submit，html 改 button 默认样式处理逻辑，core 改 hsv_rgb，button 改 RButton.rv 的 effective_size。每组 20 次，组后还原再构建。附加外部 CSS 与模板各 3 次。
- 所有组都构建 Buttons 和 Badges。rt、html 先构建 CLI，html、button、css、template 还按库、Buttons、Badges 的顺序分别执行 prepare。控制组固定两个消费端，不运行完整工作区 prepare，也不启用 affected 过滤或常驻热更新。不能把固定准备时间直接归因给组件变更。
- samples.jsonl 中 n=0 是预热或无变更对照，n=-1 为还原。surface.jsonl 单独记录公开表面增加的探针，前四类新增公有函数，最后一类新增可选 prop。同步构建真实集成测试 canvas、behavior、binary 或 branding，使用 cargo test --no-run，不代表测试已执行。prime、clean、api、restore 分开，不混入连续修改。这里未模拟破坏性签名迁移。
- 使用 BR06 的 meter.rs 记录 rustc 子进程和 MSVC link.exe。rustc 包含链接等待，多个任务可并行。链接时间为各次调用之和，不能从墙钟直接扣除。墙钟分阶段串行求和，不含文件编辑、快照和报告生成。计时包含 Cargo 检查、命令启动及包装开销。
- 统计共享 build、库生成目录和两个示例的 target，按同卷 NTFS 文件 ID 去重硬链接。before、after 为逻辑字节，changed 为新增或长度、修改时间变化的文件在本轮结束时的完整长度。分类列保留前十五项，总数包含全部。排除临时文件和已删除文件，不能视作物理写入量、实际分配簇或进程峰值。净增长为每组末次与初始之差。

### 20 轮固定双入口中位数

| 修改 | 总耗时 s | prepare s | rustc 累计 s | 链接累计 s | 每轮链接 | 变化 MiB | 20 轮净增 MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| Ruvis Canvas | 6.83 | — | 10.92 | 5.89 | 2 | 1464.5 | -26.44 |
| Ruvue Runtime | 8.62 | — | 13.92 | 7.26 | 2 | 1478.7 | -29.94 |
| Ruvue 内置 button 后端 | 18.91 | 14.56 | 4.07 | 1.33 | 1 | 589.2 | -10.77 |
| Rufluent 公共逻辑 | 6.81 | — | 11.09 | 6.45 | 2 | 1280.0 | -6.12 |
| Rufluent RButton Rust | 37.91 | 14.64 | 37.21 | 6.53 | 2 | 2029.8 | +24.05 |

固定入口测得 180 次链接。内置 button 仅重新链接 CLI，应用 Cargo 阶段中位 290 ms。其余四组每次都重链两个示例，合计 PDB 约 698 MiB，EXE 约 61 MiB。编译器产物回收可能使组末占用下降，不能外推为持续节省。常规构建没有反复净增同等体积的证据。

RButton 组第 2～20 轮中，views.rs 和 Buttons 的两个 Rust 文件各有 19 个不同摘要，Buttons RVUI 与 Badges 三个生成文件各只有一个摘要。两个应用仍全部参与编译链接。内置 button 的探针只修改实现，不改变样式输出。生成结果、CSS 与模板探针的范围不能代表所有组件。

固定入口测量还原后约 9.03 GiB（含预热组合构建和初次联编尝试的遗留物），其中增量目录 3.85 GiB、rlib 3.22 GiB、PDB 1.20 GiB、EXE 0.17 GiB。Rufluent 只新增 branding 测试构建及其依赖的准备轮就净增 1085.59 MiB。入口、profile、特性集合和构建根数量均需要控制，未单独分离各因素因果贡献。

### 公开表面变化与集成测试入口

| 修改 | 墙钟 s | 链接次数 | 变化 MiB |
|---|---:|---:|---:|
| Ruvis | 10.35 | 3 | 1663.1 |
| Ruvue Runtime | 12.68 | 3 | 1724.8 |
| Ruvue 后端 | 21.41 | 2 | 799.1 |
| Rufluent | 14.80 | 3 | 1803.5 |
| RButton 可选 prop | 57.68 | 3 | 2718.1 |

每类一次，五组 clean 对照均无编译链接。与 20 轮表相比增加了测试目标，时间差不能单独归给接口修改。Ruvis 独立测试首次准备的 rustc 无 crate 名探测返回非零，Cargo 成功但计量器拒收该轮。另一次临时公有函数缺少必要文档被编译器拒绝。正式测量在修正探针后重新执行，预热已有 Ruvis 测试产物。整个补测块结束占用 11.67 GiB，相对原 9.03 GiB 的差值含新增工作区、测试目标、依赖变体、预热重试和还原产物。未对全部目标进行线性推算。


### CSS 与模板补测

外部 button.css 三轮中位 14.94 s，修改 RButton 可见文本三轮中位 14.75 s。两组均为零 rustc 编译和零链接。文本组在集成测试入口补测后执行，三个不同 RVUI 摘要均与原值不同，恢复后七个文件摘要全部回到原值。仅修改 title 的附加对照后两轮摘要相同，不能用来证明显示行为变化。本次没有启动窗口验证渲染，也没有将多进程 prepare 时间视为常驻热更新延迟。

独立复核可直接执行 python verify.py，不需编译。复算 100 轮和 180 次链接，检查公开表面探针、生成文件摘要和还原情况。独立评审未发现 P0/P1。已根据建议核对固定提交导出与三个实验副本的文件内容，除上述六处类型替换外完全一致。用现存产物核对同步摘要采集函数，未重跑整套时序。没有采集 sccache 命中率。
## 建议验证顺序

1. BR9 先比较默认 dev、行号调试、无调试及链接器配置。固定相同上游特性集合与包选择，复测双入口和测试集合。保留可调试配置。以净占用、变化体积、链接和调试可用性共同决策。
2. BR10 验证提取和复用组件准备结果、常驻宿主、实际受影响的消费端。组件工厂身份如需调整，必须能拒绝过期实现和不匹配的接口。先确认模板与 CSS 的常驻更新，不改变静态交付。
3. BR11 对同一源码分别测同工作树连续编辑、还原到旧版本、全新工作树命中。比较增量开启、关闭、关闭加 sccache。另计 sccache 目录、命中数、不可缓存原因和总耗时。没有实测前不切全局配置。
4. BR12 再验证分层 DLL 和统一测试宿主，按实际依赖拆分。优先控制多入口重复链接，保留静态交付对照，禁止跳过增量失效和行为验证。
