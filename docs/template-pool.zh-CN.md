# 组件与样式池化对照

## 范围

本轮固定编译器基线 `2f289ca`、候选 `66e595b` 和本地 Ruvis `a47a5d889c5fbc7c65c2d86c25dbfb1e9a996e4c`。候选分支为 `codex/template-pool`。比较使用 Windows x64 CLI 普通 Release、软件渲染、默认 CRT 和 desktop。不同主线版本、Size、静态 CRT 或精简媒体构建的数值不能直接合并。

- P0 和 P3 共用自底向上的有序子树识别。相同的不可变载荷和有序子树只保留一份定义。完整连续子树可以共用一段模板，交错顺序退回单节点投影。不同的绑定、文字、父索引、列表键、插槽和生命周期依旧属于各个实例。仍有逐节点的实例记录，场景中的实际控件数量不会随模板数减少。
- P1 在 CSS 层叠、继承和作用域解析后，对有序布局声明共享公共前缀。差异部分继续按原顺序执行。动态宿主只缓存第一个视口公式前的常量前缀。颜色、效果等继续使用原有样式及效果表，未引入全属性运行时补丁解释器。
- P2 静态宿主共享相同 Slot 和 Event 的 Rust 构造函数，调用时传入组件站点。不同的列表、条件、写入和后续事件不合并。动态宿主保留 v2 的表达式数据和通用解释器，不跨实例缓存求值结果，也不新增字节码。
- P4 两条路径使用 `ruvue_view::pool`。静态宿主写入 Rust 常量，动态宿主按当前文档建立引用计数共享块。RVUI v2 继续使用现有 styleOwner 索引，合并时检查样式序列、父变体映射和查找表，避免多跳引用。宿主重新挂载或热更新时重建文档池，不跨文档复用符号索引。

## 输入与口径

| 场景 | 测量操作 | 实例行 | 不同静态块 | 重复子树模板 | 子树覆盖行 |
|---|---|---:|---:|---:|---:|
| RV-Explorer M6.1.5 | 进入文件选择器后切换深色和浅色 | 636 | 277 | 29 | 328 |
| daisyUI Pulse | 切换两种主题 | 71 | 54 | 1 | 4 |
| Fluent UI 按钮 | 14 个按钮切换 primary | 46 | 7 | 1 | 42 |

Explorer 使用冻结包 `m615-source.zip`，SHA-256 为 `334e87bd4e8fa29372a91613a61b972dc3ad24bfae9c3e2a266af33464505a01`。daisyUI 使用仓库的 `examples/dashboard/App.rv`。Fluent UI 使用 Rufluent `202380f7c593310827ea06c75cf1c249bd085611` 的 `crates/rufluent/components/button.css` 和 `tools/pool-button.rv.in` 的 Rust 按钮夹具。此样本只代表按钮样式，不覆盖整个组件库，也没有运行 React。

包体统计 EXE、RVUI 和同目录所需 DLL。每组先预热一次，随后交错顺序启动 11 次。启动计时从父进程创建子进程前至宿主记录首次提交。可见时间由父进程查询可见窗口。峰值为到首帧采样时的进程峰值工作集，不是整个会话的峰值。样式性能使用 Release inspect 宿主和 RUVUE_TRACE 的 styleMs，单位换算为微秒。每个版本三轮，每轮先预热一次双向切换，再测 15 对切换，共 90 次。每次切换后检查对应文字。样式指标只计宿主选择和生成样式的工作，布局、绘制和端到端耗时另计。P90 用最近秩。一次机器上的样本不构成显著性结论。

## 对照结果

每格按基线 → 候选排列。时间和工作集为中位数。

| 场景 | 包体 B | 窗口可见 ms | 首帧 ms | 峰值工作集 MiB | 样式更新 μs |
|---|---:|---:|---:|---:|---:|
| Explorer 静态 | 14,885,376 → 14,414,336 | 44.14 → 45.66 | 157.56 → 160.32 | 43.69 → 43.46 | 62.40 → 57.45 |
| Explorer 动态 | 13,604,298 → 13,727,816 | 70.59 → 62.65 | 187.26 → 179.32 | 57.86 → 50.94 | 143.95 → 114.45 |
| daisyUI 静态 | 11,828,224 → 11,787,264 | 46.93 → 47.67 | 163.08 → 164.28 | 36.82 → 36.88 | 34.10 → 31.20 |
| daisyUI 动态 | 12,136,446 → 12,282,771 | 50.71 → 48.93 | 168.72 → 162.72 | 38.79 → 38.69 | 71.70 → 59.75 |
| Fluent 按钮 静态 | 10,469,888 → 10,400,256 | 50.29 → 47.78 | 109.09 → 106.87 | 23.87 → 23.78 | 14.50 → 12.15 |
| Fluent 按钮 动态 | 12,027,024 → 12,169,872 | 48.33 → 48.72 | 104.76 → 103.34 | 25.79 → 24.76 | 19.45 → 14.35 |

| 场景 | 首帧 P90 ms | 样式更新 P90 μs | RVUI B | 每次更新的控件数 |
|---|---:|---:|---:|---:|
| Explorer 静态 | 163.13 → 167.54 | 76.50 → 69.50 | — | 126 → 126 |
| Explorer 动态 | 207.77 → 185.97 | 165.60 → 140.00 | 414,154 → 396,360 | 126 → 126 |
| daisyUI 静态 | 172.47 → 169.90 | 46.80 → 37.10 | — | 97 → 97 |
| daisyUI 动态 | 194.21 → 173.64 | 87.40 → 71.20 | 77,822 → 77,715 | 97 → 97 |
| Fluent 按钮 静态 | 122.14 → 122.18 | 16.30 → 13.80 | — | 44 → 44 |
| Fluent 按钮 动态 | 113.79 → 108.87 | 28.40 → 16.30 | 21,648 → 21,648 | 44 → 44 |

静态包体三组均减少。Explorer 静态包减少 460 KiB，首帧中位数增加 2.76 ms。动态宿主增加了模板索引、样式前缀和文档内缓存代码。Explorer 的 RVUI 少 17,794 B，整包仍多 123,518 B，首帧附近峰值工作集减少约 6.93 MiB。其余两组动态包同样变大。六组样式更新的中位数均降低。此结果不代表渲染帧率或所有应用的启动耗时均改善。

## 复测

从隔离工作树构建相应版本的 CLI，准备同源 Explorer 副本和 Rufluent。将 Explorer 工作区中 ruvue 和 ruvue-build 指向对应本地 crates 路径，保留原有 default-features，根补丁 ruvis 指向固定 Ruvis 源码的 crates/ruvis。CLI 和静态生成代码使用同一版 runtime。使用新的目标目录，不要复用已经打包的路径。以下命令从含基准脚本的工作树执行，环境变量分别指向两个 CLI、隔离的 Explorer App.rv、Rufluent 和 Ruvis 根目录。

```powershell
$keys = 'fluent-static','fluent-dynamic','daisy-static','daisy-dynamic','m615-static','m615-dynamic'
python tools/stage-pool.py target/compare/artifacts base $env:BASE_CLI $env:EXPLORER_APP $env:RUFLUENT
python tools/stage-pool.py target/compare/artifacts candidate $env:CANDIDATE_CLI $env:EXPLORER_APP $env:RUFLUENT
python tools/bench-pool.py target/compare/artifacts parity fluent daisy m615 --explorer-smoke (Join-Path (Split-Path (Split-Path $env:EXPLORER_APP)) smoke.json)
python tools/bench-pool.py target/compare/artifacts compatibility fluent-dynamic daisy-dynamic m615-dynamic
python tools/bench-pool.py target/compare/artifacts startup @keys --rounds 11
python tools/bench-pool.py target/compare/artifacts styles @keys --rounds 15
```

设置 `RUVIS_PATH` 指向固定版本，建议隔离 `RUVUE_CACHE_DIR`。检查用的动态文档从同一份发布文件解码，仅将 mode 调整为 inspect 后重新编码，不参与发布体积统计。单次测量、各项中位数和 P90 写入 artifacts 目录。跨版本检查交换 EXE 和 RVUI 并验证首次提交。

## 功能验收

- `cargo test --workspace --locked` 共 298 项通过，49 项按原配置忽略。严格 Clippy 和格式检查通过。
- `crates/ruvue-backend-ruvis/tests/fixtures/template-pool` 的两个计数器分别执行添加、重置和派生值检查。静态和动态各 9 步，校验站点不同及二进制往返。
- Windows PowerShell 5.1 下 `tools/check-rust-watch.ps1 -Binary <CLI> -Pure -Saves 3` 和 `-Components` 均通过。前者核对进程与窗口，后者核对父组件和子项保留各自状态。
- 三组应用分别用新旧宿主交叉加载对方 v2 文件，六次均到达首帧。
- 以相同浅色主题和 1 倍缩放比对初始渲染，每个案例四份 PNG 字节相同。Explorer 的 15 步、dashboard 的 30 步及按钮的 2 步场景均在新旧双宿主通过。1080 次切换后的无变化检查均记录为 0 个样式更新。
