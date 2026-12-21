# Ruvue 验证分级与复验

在仓库根目录使用 PowerShell 7、Python 3.12 和项目 Rust 工具链。先用 `-Plan` 查看实际命令。默认 Core 保留格式、依赖边界、编译器与后端全特性、严格 Clippy、工作区和独立 CLI 配置。原有 `-Native` 与 `-WebParity` 可叠加。

| 责任人 | 入口 | 范围 |
| --- | --- | --- |
| 开发 | `./tools/verify.ps1 -Level L0` | 格式和工作区静态检查 |
| 开发 | `./tools/verify.ps1 -Level L1 -Base main` | Git 直接改动的包 |
| 交付 | `./tools/verify.ps1 -Level L2 -Base main` | 反向依赖闭包、严格检查、适用的视觉验证 |
| 集成 | `./tools/verify.ps1 -Level L3` | Core、默认特性 Clippy、所有 CLI 忽略项、Chrome、独立 V8、网络图片、运行时探针、事件联编、CSS 与 Web 封版、Rust 热构建 |
| 发布 | `./tools/verify.ps1 -Level L4` | L3、离线打包演练、release 工作区测试。另附跨平台与真机证据 |

`-Base` 应指定任务起始提交。计算合并基点到工作树的差异，包括暂存、删除、移动两端和未跟踪文件。省略基点只看本地未提交差异。未知影响、空集合、清单和共享边界升级 L3。独立 V8 工程依赖 runtime 与 QuickJS，L2 闭包触及任一即升级。`-Package` 和单独指定的 `-Case` 用于定向复现，交付时须重新按基点选择。

```powershell
./tools/verify.ps1 -Level L1 -Package ruvue-web -Reuse
./tools/verify.ps1 -Level L1 -Case boxes -Reuse -Report target/boxes.json
./tools/verify.ps1 -Level L2 -Base main -Plan
python tools/test_verify.py
python tools/test_css_parity.py
```

[CSS 批量验证](../tools/css-compat/batch/README.md)使用调试版 CLI、Chrome、Playwright、Pillow 和 psutil。用 `./tools/verify.ps1 -Level L1 -CssCase grid_lines` 复现单组，`-CssCase all` 覆盖当前批跑清单。L2 仍计算反向依赖。升级至 L3 时忽略筛选，执行完整独立门禁、批量脚本默认 V8 和独立 QuickJS。

视觉组包括 inline、boxes、controls、editors、groups、vectors、edges、baselines。需 Chrome、Playwright 和 Pillow。L3/L4 另需固定且干净的 Ruvis 工作树（RUVIS_PATH）、OpenSSL、Node、TypeScript（RUVUE_TSC_JS 可指向 tsc.js）及各封版脚本原有的桌面依赖。全量验证不得使用定向选择。GPU、系统输入法和原生输入须保留专用环境验收。

## 证据与缓存

每次检查读取 target/verification/report.json 或指定的报告。阶段包含命令、耗时、状态、Cargo 新构建与新鲜产物数、可执行目标及测试行。pending 表示尚未执行，failed 表示失败，reused 附复用依据。deferred 需另行补证。并发任务分配独立工作树、报告和可写 target。交付时列出提交、工作树差异、已跑、复用、未选、待验和失败项。

- 验证命令关闭 dev 调试符号，保留断言。CLI 独立构建与 workspace 的可执行文件路径和摘要都一致才复用。普通测试已覆盖时原生阶段只跑 ignored。
- `-Reuse` 仅允许本地纯模块成功结果或静态 boxes 参考图复用。模块键覆盖仓库路径、Git 文件及内容、命令、环境、平台和工具链。自定义 Cargo 配置、包装器和 CI 禁用模块复用。变更后重新计算，失败不写成功记录。
- 仅 Windows 的自包含 boxes 可读参考缓存。校验浏览器版本、通道、字体内容、平台、脚本、输入、视口、缩放和主题，五帧一致且摘要完好才命中。原生仍逐场景启动独立进程，由 CLI 管理共享宿主与文档。L3/L4 每次重新采集。
- 跨工作树只共享 Cargo 自身的依赖下载缓存。可写 target 会产生构建锁竞争和路径污染，宿主及链接产物不直接搬运。未将未经实测的 sccache 收益计入结果。

## GitHub Actions

PR 按反向依赖分组并行，不确定时跑完整 Core 和独立 V8。主线、发布分支和每日 UTC 02:27 跑回归及 Linux/macOS 纯库，定时记录上次成功阶段耗时。浏览器稳定性任务单列。可信主线和发布引用使用独立的 Windows 自托管 ruvue-desktop 执行器，设置仓库变量 RUVUE_DESKTOP_RUNNER 为 enabled，RUVUE_RENDERER_SHA 为完整提交，执行器设置 RUVIS_PATH。版本标签执行 L4。未配置时桌面验证待补，PR 不调度自托管机器。

## Windows 本地实测

基线 a4bf19a，Ruvis 141f46d，rustc 与 Cargo 1.100.1。原脚本只加阶段时间戳。两版共用已下载的离线依赖和同一个 rustc 计数包装器，依次使用独立空 target，再原地各跑一次。冷指项目产物为空，系统文件缓存未清空。下面是没有并发视觉任务时的一对样本，单位秒。初测受并发任务影响，冷 205.28 → 199.78，热 56.62 → 59.70。

| Core 阶段 | 原冷 | 新冷 | 原热 | 新热 |
| --- | ---: | ---: | ---: | ---: |
| 格式及依赖树 | 2.27 | 2.24 | 2.21 | 2.35 |
| 编译器与后端全特性 | 39.64 | 30.42 | 3.12 | 2.91 |
| Clippy | 30.78 | 32.18 | 0.70 | 0.69 |
| 工作区 | 79.82 | 64.16 | 27.01 | 26.92 |
| 独立 CLI 含产物核验 | 36.44 | 32.27 | 20.76 | 21.08 |
| 总计含调度 | 189.01 | 161.53 | 53.79 | 54.14 |

冷运行少 14.5%，热运行增加 0.34 秒。冷启动非探测 rustc 调用 743 → 729，含 link 输出的调用 433 → 419（包含库，不能当作最终可执行文件链接次数）。热运行两版均为 4 和 2。新版 Cargo 阶段冷构建产生 69 个非 fresh 可执行目标，热运行 0 个。四份日志按测试名和通过、忽略状态比较多重集，均为 824 条通过、91 条忽略，含不同特性配置的重复名称。独立 CLI 与工作区二进制不同，保留两次执行。开发期 ruvue-web 单包首次 5.87 秒，命中两次分别 0.45、0.45 秒。

新版 Core 加 Native 和 WebParity 用时 256.91 秒。21 条额外原生测试、2 组行内宽度和 60 组其他视觉检查通过。旧版在 Editor 的 Tab 焦点断言失败，无法比较整套总时间。两端夹具采用可聚焦按钮，保留原断言。16 组 boxes 首跑 33.99 秒，参考图全命中 15.52 秒，故意损坏一条后 19.18 秒且仅重采一条，每轮均有 15 次共享宿主命中。

全量入口要求两仓干净，执行结束再次核对提交与工作树。仅 revision_verified 为真且所有阶段成功时可用于该提交的本机全量证明。
