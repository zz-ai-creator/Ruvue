# BR9–BR10 框架开发构建对照

## 范围和复现

沿用 ../br78/graph.json 固定的三个提交，在三个 codex/br06 工作树旁的独立副本中测量。只调整 Rufluent 的六处旧 WebElement 路径，与 BR8 对齐。原始提交未经这项修正无法联编。三个副本位于 Ruvue-br06/target/br910。未修改产品、工具链默认值或 main。

Windows x64、rustc 1.100.1 MSVC、VS 2022 x64 Native Tools、Python 3.12。沿用 BR06 的本地 Skia 包，SHA256 为 a2dbd247fb6c8145826d77fea4653f2e0ebbf6ed61fb4f5d17197e4d9ecf6ee7。使用 [Mozilla sccache 0.23.0 Windows MSVC x64](https://github.com/mozilla/sccache/releases/download/v0.23.0/sccache-v0.23.0-x86_64-pc-windows-msvc.zip)，install.py 核对固定摘要并只在实验目录释放可执行文件。

现有报告运行 python verify.py 可离线复算。全量复现需新的 target/br910、空闲的本地端口 44819，预先备齐 Cargo 依赖，使用同级 Ruvis-br06、Ruvue-br06、Rufluent-br06 和与 BR8 相同的 Skia 包。在开发者 PowerShell 内设置 SKIA_BINARIES_URL 为该包的 file URL。以下顺序重建测量数据。

```powershell
$env:RU_CACHE='off'
python install.py <sccache-zip>
python config.py
python start.py
python batch.py A C D B E F
python verify.py --export
python verify.py
```

## 设计

| 组 | 本地增量 | dev.debug | sccache |
|---|---|---|---|
| A | 默认开启 | 2 | 否 |
| B | 关闭 | 2 | 否 |
| C | 关闭 | 2 | 是 |
| D | 关闭 | 0 | 是 |
| E | 默认开启 | 0 | 否 |
| F | 部分开启 | 0 | 是 |

F 组仅对应用工作区中的 ruvis、ruvue-runtime、rufluent，CLI 工作区中的 ruvue-backend-ruvis 以及独立 Ruvis 测试的 ruvis 开增量。F 组两个应用 bin 关闭增量。使用 Cargo 自身的包配置，不更改任何依赖指纹。调试信息 0 删去 Rust 调试信息，不提供完整源码断点和变量检查能力。独立 Ruvis 探针也显式采用本组配置，A–C 会覆盖独立根原有的 debug=0。

每组一个空 target，单独启动 sccache 服务和空缓存，每组缓存上限 10 GiB。关闭 RuCache。同一组内共享构建结果。A 使用 start.py 预热，其余组在 run.py 中预热。独立冷启动与预热不参加五类热修改总计。顺序执行，未清系统页缓存。A、C、D、B、E、F 各轮固定相同输入。每类只做一次受控内部实现编辑和一次原样恢复，分别统计。没有重复抽样的置信区间，微小差距不用于判断优劣。未计跨机器或跨工作树命中率。

采用 BR8 的源位置，往函数体写入 black_box(101u32)。修改的是实际消费的 Ruvis 快照、公共颜色算法、Worker::submit、内置 button 默认样式分支和 RButton 的 Rust 逻辑。消费端为 Buttons、Badges。后端和组件需额外用 CLI 为组件库、两个应用依次 prepare。应用和 CLI 是可执行文件，单列的链接累计包含并发。编译累计为带 crate 名的 rustc 包装器时间，含缓存查询、命中恢复、并行和等待链接。三列时间不可直接相加。CLI 二进制的 crate 名也叫 ruvue。采样不含快照耗时。

统一入口先从 Ruvue 构建 CLI，从 Rufluent 构建两个示例并显式选中 ruvue 门面。随后从 Ruvue 额外组合构建 CLI 和门面，再回到原入口。两条路径的目标集合都覆盖 CLI、门面和示例，但工作区、锁文件和特性解析上下文不同。实验衡量的是重复请求的边际成本，没有证明两套 rlib 能直接互换。最后单独用 Ruvis 自己的工作区构建 canvas 集成测试（desktop，--no-run）。未执行运行时或视觉回归。

磁盘取构建完成时快照。按 NTFS 文件 ID 去重同卷硬链接，统计 target、组件库生成文件和两个应用生成目录，再加独立 sccache 的全部文件逻辑长度。统一入口、混合入口、追加独立测试三个检查点分开列出。不含所有组共用的 SDK、Cargo 源码下载、实验脚本、日志和源码副本。changed 是新增或修改文件结束时的逻辑长度，不能当作系统写入量。每轮的 before 与 after 按 BR8 方式保留总数及前十五项分类。

命中率分母仅含缓存命中和未命中。服务不接收的链接目标、增量编译及 Cargo 自身判断无需重编的请求均不计入该分母。无可缓存请求时不报 0%。服务统计按阶段取差，停服前核对缓存错误。summary.json 时间单位毫秒、容量 MiB，evidence.json 保留原始调用、字节数、变体、生成文件摘要和增量目录。受控比较时请先分开新编辑和恢复旧内容。

## 结果和取舍

[六组逐项时间、命中及磁盘表](results.zh-CN.md)由 python tables.py 生成。

- 日常开发推荐先试 E。相对 A，五次新修改从 84.85 s 降至 55.77 s，统一入口从 6095 MiB 降至 2213 MiB。九次链接累计由 27.69 s 降至 9.27 s。需要调试符号时保留 A。尚未测仅行号配置。
- 磁盘优先可试 D，统一入口含缓存 1652 MiB，但新修改合计 93.89 s。B/C 对照显示在关闭增量且 debug=2 时，sccache 恢复旧源码节省约 42 s，新修改没有命中。不据此判断 CI 或新工作树收益。F 仅比 E 节省约 182 MiB，应用本身关掉增量后仍需重建。本轮没有测试 debug=0 且完全关闭增量、禁用缓存的第七种组合。
- 推荐固定命令组合，在 Ruvue 构建 CLI，在 Rufluent 构建直接消费门面的示例。E 混用两个工作区重复请求门面，单次额外消耗 26.45 s 和 1119.64 MiB。这个结果不能作为跨工作区覆盖指纹或跳过独立框架验证的依据。需要两种解析上下文的验证仍应保留。
- E 的两次 prepare 占五类新编辑总时间近一半。下一步优先验证生成结果复用和受影响组件筛选，然后再决定是否试点 DLL。所有结论只覆盖本次 Windows 目标和两个真实示例。
- 各组 Cargo 命令均成功。每组 calls.tsv 均出现两条没有 crate 名的 rustc other 非零返回，缓存组在停服时对应两次 Compilation failures。没有命名 crate 或链接调用失败。计量器不记录此类探测的完整参数，无法进一步归因。独立复算通过，已增加缺组、乱序和逐类链接次数检查。

## BR11–BR12 日常配置复测

在同一父目录下的 Ruvis、Ruvue、Rufluent 三个独立工作树中使用 Cargo 自带的工作区配置发现、lockfile 和指纹。日常构建从各自根目录执行，不能只在外部目录指定 --manifest-path。Ruvis 选择 desktop，Ruvue 只选 CLI，Rufluent 选择门面、组件库并追加所需消费端。不要跨工作区复制 target 指纹或将门面重复放进 CLI 组合构建。Cargo 仍负责判断是否需要重编，上游快照来源由 Rufluent 的 ruvis_pin.py 核对。未改系统 PATH、CI 显式环境变量、默认 Ruvis 特性或正式发布配置。

| 工作区 | 日常 | 完整调试 |
|---|---|---|
| Ruvis | cargo ui-dev | cargo ui-debug |
| Ruvue | cargo ui-dev | cargo ui-debug |
| Rufluent | cargo ui-dev -p rufluent-buttons | cargo ui-debug -p rufluent-buttons |

Rufluent 必须先按其开发指南生成视图。两种配置都保留断言，产物分别在目标目录的 debug 和 dev-debug 下。调试配置按需构建，会占用额外磁盘。

使用 python daily_report.py 核对留档。若需重建数据，请遵照上文的原生工具链、离线依赖和 Skia 设置，将 BR_DAILY_ROOT 设为三个工作树旁尚不存在的新目录的绝对路径。不要设置 CARGO_INCREMENTAL、CARGO_PROFILE_* 和 CARGO_BUILD_BUILD_DIR。此实验在独立副本中设置同一组临时 CARGO_TARGET_DIR，避免用户目录及外部缓存参与。按以下顺序在本目录运行。

```powershell
python run.py daily
python isolation.py
python daily_report.py --export
```

按 BR9 的 A 组归档作为修改前基线。两次均用相同的两个消费端、五类编辑、同版工具链和相同 Ruvis 快照，每类取一次。编辑过程不含还原。独立 Ruvis desktop 在五类修改后单列，不能与原 A 组附加测试的不同目标直接比较。此次只编译和核对生成物，没有运行图形验收。

| 修改 | A 组墙钟 s | 日常墙钟 s | 日常 rustc 累计 s | 日常链接累计 s |
|---|---:|---:|---:|---:|
| Ruvis Canvas | 7.39 | 4.24 | 6.12 | 1.95 |
| Runtime | 7.90 | 4.94 | 6.98 | 2.02 |
| 内置 button 后端 | 20.50 | 17.19 | 3.35 | 0.67 |
| Rufluent 公共逻辑 | 7.79 | 3.92 | 5.63 | 2.00 |
| RButton Rust | 41.28 | 25.00 | 16.54 | 2.00 |
| 合计 | 84.85 | 55.29 | 38.62 | 8.63 |

同一组入口的 A 组 rustc 累计 83.59 s、链接累计 27.69 s，日常构建仍有 18 次具名 rustc 调用和 9 次链接。统一入口产物 6095.03 → 2213.39 MiB，按文件 ID 去重。额外构建独立 Ruvis desktop 后为 2.60 GiB。三个仓库都生成完整符号时合计 9.76 GiB，切回日常入口的 408 条 Cargo 产物记录均为 fresh。两次耗时不可用于估算其他机器或全部测试入口。
