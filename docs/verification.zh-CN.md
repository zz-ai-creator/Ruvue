# Ruvue 验证分级与复验

在仓库根目录使用 PowerShell 7、Python 3.12 和项目 Rust 工具链。先用 `-Plan` 查看实际命令。默认 L1 只跑定向验证。显式 `-Level Core` 保留格式、依赖边界、编译器与后端全特性、严格 Clippy、工作区和独立 CLI 配置。原有 `-Native` 与 `-WebParity` 可叠加。

| 责任人 | 入口 | 范围 |
| --- | --- | --- |
| 开发 | `./tools/verify.ps1 -Level L0` | 格式和工作区静态检查 |
| 开发 | `./tools/verify.ps1 -Level L1 -Base main` | Git 直接改动的包 |
| 独立模块复验 | `./tools/verify.ps1 -Level L2 -Base origin/main` | 反向依赖闭包、严格检查、适用的视觉验证 |
| 主线和开发分支推送 | `tools/ci_scope.py` | 按变更合并选测，查看 Actions 摘要中的任务与跳过项 |
| 每日及强制完整回归 | `./tools/verify.ps1 -Level L3` | Core、默认特性 Clippy、所有 CLI 忽略项、Chrome、图片提供器、运行时探针、事件联编、CSS 与 Web 封版、Rust 热构建 |
| GitHub 发布 | `./tools/verify.ps1 -Level L4` | L3、离线打包演练、release 工作区测试。另附跨平台与真机证据 |

`-Base` 应指定任务起始提交。计算合并基点到工作树的差异，包括暂存、删除、移动两端和未跟踪文件。省略基点只看本地未提交差异。本地 L1 遇到未知影响、空集合、清单和共享边界时停止并要求显式选择包或用例。L2 独立命令遇到这些情况会升级 L3，只在完整环境执行。`-Package` 和单独指定的 `-Case` 用于定向复现，交付时由 CI 按基点重选。

```powershell
./tools/verify.ps1 -Level L1 -Package ruvue-web -Reuse
./tools/verify.ps1 -Level L1 -Case boxes -Reuse -Report target/boxes.json
./tools/verify.ps1 -Level L2 -Base main -Plan
python tools/test_verify.py
python tools/test_css_parity.py
```

[CSS 批量验证](../tools/css-compat/batch/README.md)使用调试版 CLI、Chrome、Playwright、Pillow 和 psutil。用 `./tools/verify.ps1 -Level L1 -CssCase grid_lines` 复现单组，`-CssCase all` 覆盖当前批跑清单。L2 仍计算反向依赖。升级至 L3 时忽略筛选，执行完整独立门禁、批量 Rust 宿主验证。

视觉组包括 inline、boxes、controls、editors、groups、vectors、edges、baselines。需 Chrome、Playwright 和 Pillow。L3/L4 另需仓库内的 Ruvis 快照（将 `RUVIS_PATH` 指向 `vendor/ruvis`）、OpenSSL、Node及各封版脚本原有的桌面依赖。全量验证不得使用定向选择。GPU、系统输入法和原生输入须保留专用环境验收。

## 证据与缓存

每次检查读取 target/verification/report.json 或指定的报告。阶段包含命令、耗时、状态、Cargo 新构建与新鲜产物数、可执行目标及测试行。pending 表示尚未执行，failed 表示失败，reused 附复用依据。deferred 需另行补证。并发任务分配独立工作树、报告和可写 target。交付时列出提交、工作树差异、已跑、复用、未选、待验和失败项。

- 验证命令关闭 dev 调试符号，保留断言。CLI 独立构建与 workspace 的可执行文件路径和摘要都一致才复用。普通测试已覆盖时原生阶段只跑 ignored。
- `-Reuse` 只控制静态 boxes 的 Chrome 参考缓存。每次都执行已选模块的测试。L3/L4 在本地复制并校验已构建的 Debug CLI，避免集成测试重新链接同一路径。独立 CSS 验收自行准备缺少的 CLI。
- 本机 RuCache 可跨工作树共享同仓依赖构建产物。仍隔离工作区、显式 target、生成式宿主和 CI 任务，编译命中不能代替测试。静态 boxes 的独立参考缓存、CI 的受信任验收凭据及宿主来源校验保持独立。

## 随库视觉基准

本地 CSS 批量测试在匹配的 Windows 环境优先使用 [随库清单](../tools/css-compat/visual/windows-warp/manifest.json)。运行前按 CSS 工具原有流程在 tools/css-compat 下执行 npm ci。独立场景、系统字体映射、其他渲染环境和托管 CI 继续现场验证。CI 在前置检查中额外校验随库数据。

在仓库根目录运行以下命令。第一条只校验数据完整性，第二条运行所有参考端断言且不启动 Chrome，第三条用已经构建的两个 CLI 完整执行两条原生路径。

```powershell
python -B tools/css-compat/batch/reference.py --inspect
python -B tools/css-compat/batch/reference.py
python -B tools/css-compat/batch/run.py target/debug/ruvue.exe --seal target/release/ruvue.exe --baseline tools/css-compat/visual/windows-warp
```

- 清单使用 ru-visual-v1。cases 按执行顺序登记用例，inputsSha256 覆盖用例定义、参考夹具、样式和依赖清单，environment 记录浏览器、渲染配置、驱动及字体摘要。files 逐个绑定 PNG 和压缩的浏览器观察记录。每次重放都核对浏览器调用、实参、视口、动作、返回顺序和最终产出的场景与文件。Rust 实现变化只需重新运行测试。
- 参考数据只来自 Chrome。相同 PNG 按 SHA-256 去重。浏览器几何、计算样式和内存截图随用例重放，原有逻辑、像素和两条原生路径的交叉断言继续执行。指定 --baseline 时缺失、损坏或环境不符直接失败。自动选择只在匹配的环境复用。通过 --browser 单独指定真实浏览器可以强制现场跑。用例筛选仍会校验完整参考序列，仅执行选中的原生用例。
- [Inter Variable 和许可证](../tools/css-compat/visual/fonts/Inter-LICENSE) 随库提供。Chrome FontFace 和 Rust Canvas2D 使用相同字节及 RuReference 别名校验六个字形的宽度。现有系统字体用例仍依赖 Windows 的 Arial、Calibri、Consolas 和 Segoe UI，固定文件摘要并在采集时通过 CDP 核实字体。不得用另一字体替换原有基准追求通过。
- 生成新候选时指定 RUVUE_BROWSER、RUVUE_VISUAL_PROFILE=windows-warp-v1、RUVUE_LOCAL_WARP=10.0.19041.5794，使用清单指定的 Chrome 与驱动。候选目录必须不存在。分别对现场和候选运行相同的 --seal 命令，用下列命令核对，审查差异后再整体替换旧目录，删除失效帧。更新字体另用 python -B tools/css-compat/visual/font_probe.py target/new-metrics.json 采集，运行 cargo test --locked -p ruvue --test visual_font 复验。日常验收不会改写基准。

```powershell
python -B tools/css-compat/batch/reference.py --capture target/new-reference
python -B tools/css-compat/batch/reference.py --verify target/new-reference
python -B tools/css-compat/batch/reference.py --verify target/new-reference --compare target/live/report.json target/offline/report.json
```

## GitHub Actions

Windows x64 的桌面、投影和受影响模块作业通过 [ci_skia.py](../tools/ci_skia.py) 核对锁文件中的 `skia-bindings` 版本，下载包含 SVG、文字布局和 WebP 的 rust-skia SDK。只有归档 SHA-256 匹配后才向后续 Cargo 步骤设置 `SKIA_BINARIES_URL`。每个宿主仍按自己的 Cargo 特性选择渲染路径。升级 SDK 时一起检查版本、下载地址、归档摘要与 Ruvis 要求的 ICU 数据。

CSS 批次在运行前后核对 Ruvis 源文件清单，单独记录 Ruvue 提交号。跨作业传递宿主时，每个分包携带一份 `icudtl.dat`，收集端核对文件摘要、每个宿主的索引和所有分包的一致性。

### 桌面指纹与复用

[指纹检查](../tools/ci_fingerprint.py)只信任本仓库主线或发布分支成功推送产生的 Verification 归档。通过运行编号、尝试次数、来源提交、必需作业、归档摘要和逐文件摘要核对身份。最长有效期 72 小时，部分复用沿用原到期时间。缓存缺失、损坏或无法确定来源时冷跑。

- 桌面 L3 仅在提交、工具链、渲染器、运行器镜像、字体、浏览器、DPI、测试计划及证据一致时沿用。报告逐阶段标出原运行和耗时。L4 仍预取锁定依赖、离线打包并执行 release 测试。其他平台、投影、文档和专机验收独立判断。
- 部分命中时，静态 Boxes 可复用五帧一致的 Chrome 参考。离线批量宿主还要逐项匹配生成源码、清单、实际锁文件和可执行文件摘要。每个场景照常生成新文档、执行和比对，生成式 Rust 和预览宿主分别校验并独立执行。
- 每日、手动和 PR 完整验收不读复用结果来跳过测试。每日另核对可用的同提交历史清单和像素。独立探针在隔离作业中对照冷、热和损坏回退，不签发发布凭证。
- desktop-build 准备共享调试版 CLI。desktop-release 构建或复用发布版 CLI，同时启动 rust、hosts、runtime 和离线宿主编译。各组任务独立上传报告，rust 负责基础检查，hosts 负责真实宿主，runtime 负责引擎、图片提供器、运行时探针、事件联编和视图检查，web 使用发布版执行 Web 生命周期和热更新检查，css-core 负责核心检查和像素对照，geometry 负责裁剪与移动，css 执行独立场景，interaction 检查指针与弹出层，batch 负责批量场景。失败时可单独重跑失败作业及其下游。desktop 检查运行编号、版本、CLI 摘要、阶段归属和 CSS 分组并集后，再核对原始基线。
- CSS 批量验收由 css-compile 并行准备宿主。7 个 Rust 任务按原有分组分配构建，另两个任务准备预览宿主和静态宿主。desktop-batch 在另一台 Runner 上重新生成 Chrome 对照和宿主源码，核对环境、源码、依赖锁文件及可执行文件后再运行全部用例。环境指纹缺失时在验收机重新编译。构建成功不能替代用例通过。
- 环境指纹可用时，desktop-build 在调试版 CLI 的构建目录中使用 Cargo 一次性生成测试程序。消费端核对工作目录和摘要，恢复编译时指定的 CLI，实际运行所有分配的测试。缺少指纹时各组仍执行 Cargo。report.json 中的 testBuild 与 hosts.testCommands 分别记录构建和实际执行命令。
- Web 工作区测试与 CSS 核心检查共用同机 Cargo 产物，Web 生命周期和热更新在另一台机器上共用作业内构建目录。批量字体预热使用独立进程回放字母表，仍验证截图尺寸、颜色和摘要。
- hosts、views、native 三组按 Cargo 测试目标分配真实宿主，逐组单线程执行。runtime 负责引擎、事件和图片提供器，warm 负责视图检查。新增 CLI 测试目标未分配时阻断汇总。
- desktop-build 与调试版 CLI 并行准备 Chrome 参考。关系、序列和独立场景可使用本轮经摘要校验的输入和截图。需要绘制回调的场景在消费端现场准备。desktop-negative 使用相同发布版 CLI 提前执行两种宿主模式下的零宽视口拒绝检查，回放前核对执行环境、源码与诊断，环境指纹缺失时在回放机执行。生成式宿主每包最多三个独立进程并发，按原顺序执行断言。batch.json 中的 generated.packs 记录准备、启动、执行（含渲染截图）、动作和截图验证时间。并发进程用时有重叠，使用 execution 读取整包执行时长。pathComparison 记录逻辑断言和跨路径相同帧数，相同帧仍须通过原始对照。
- 盒模型先比较节点标识、逻辑边界和背景，再核对实际像素。批量报告的 `referencePixels` 记录同进程的原始 RGB 缓存命中、解码次数、耗时（纳秒）和驻留像素字节数。缓存按 PNG 内容索引，上限 32 MiB，跨机仍传 PNG。区域 `maeBand` 仅用于诊断，零变化为 exact，非零 MAE ≤ 0.5 为 low，随后至 1.5 为 medium，超过 1.5 为 high。原有零差异和区域断言继续决定通过与否。
- 顶层 Cargo 阶段的 `cargoProfile` 记录 dev、test 或 release。常规单测保留调试断言，运行时探针和 L4 工作区 Release 测试使用 `--release`。
- 冷跑时查看 verify-batch 中的 cross-runner.json。producers 记录各组构建用时和来源，hits 和 total 记录实际复用数及宿主总数，rebuilt 记录消费端重编单元数。并行任务耗时不能直接相加作为实际等待时间。
- 查看 verify-desktop 内的 fingerprints.json、fp-metrics.json 和阶段报告。各组日志在对应的 verify-组名 产物中，CSS 耗时见 verify-css-core、verify-geometry、verify-css、verify-interaction 和 verify-batch 内的 timings.jsonl。组件探针结果在 verify-projection 的 component-probe.json。热回放对照只统计桌面 L3，不含队列和其他平台。

### 开发和合入

1. 日常开发按需运行 L0 或 L1。要求仅云端验收时跳过本地测试。推送后报告 SHA、CI 链接和待验项即可返回。失败时通知并向前修复，不自动转本地全量。
2. 主线比较推送前后的完整差异，删除和移动两端都参与分类。开发分支还合并相对 origin/main 合并基点的差异。普通 Markdown 和 `docs/media/` 下的展示图片、视频、JSON、CSV 走轻量文档检查，包括链接、索引、示例一致性、素材非空和 JSON 解析。该目录仅存放展示素材。生成参考重建 CLI 核对，测试基线、场景和依赖清单仍按各自用途选测。编辑器运行测试与构建，已映射示例运行场景。Rust 模块按反向依赖及领域追加 CSS 批量对照、模板宿主或 Web 跨语言检查。混合改动取并集。
3. 可在本地整合多项改动，核对远端 main 后普通快进推送。无需 PR。远端已前进时先整合新提交，禁止强推。
4. 共享契约、依赖、CI、未知影响、缺失推送基准、release/** 推送、每日任务、手动 Verification、合并队列及可选 PR 执行完整 L3。草稿转正式评审不重复触发。版本标签 v* 执行 L4。发布前必须核对同一提交的完整 Ruvue Gate、reference、标签 L4 和专机结果，缺失或失败时禁止发布。
5. [主线规则](../.github/ruvue-main.ruleset.json)保留禁止删除及禁止强推。主线允许先推送后验收，已推送不代表已通过。

日常分支推送、PR 和合并队列选中跨平台任务时，在 Ubuntu 上运行 Web、CSS、解析器和视图四库测试。每日回归、手动 Verification 和版本标签 `v*` 还必须在 `macos-15` ARM64 和 `macos-latest` 上运行同一组测试。三个平台全部通过才可通过对应门禁。若所有失败的前置任务都由 GitHub 明确标记为 macOS 托管机未分配，[恢复工作流](../.github/workflows/retry-macos.yml)只重试未通过的任务一次。真实测试失败不自动重试。

### 证据与运行环境

[工作流](../.github/workflows/verification.yml)在一次性托管 Windows 虚拟机核对仓库内的 Ruvis 源码清单及每个输入文件的 SHA-256。使用已安装的 Chrome 并保留每次连续五帧稳定性及实时差异报告。托管 Windows 使用软件光栅化。Groups 的 18 组八点 RGB 和 Edges 的 8 组整图 RGB 使用[两份独立 Chrome 基准](../tools/ci-chrome.json)。原生输出逐字节对应原桌面封版的 Chrome 数据，托管 Chrome 对应 Windows 运行器的独立采集。两边均按 SHA-256 精确检查。两者同时漂移至相同值仍失败。其他场景的判断方式见下文。报告的 `comparison=dual` 表示双基线验收，`liveEqual` 单列实时相等性。不得将双基线通过报告为跨环境零差异。任何基准更新必须独立检查 Chrome 原始证据、夹具、浏览器及渲染路径，禁止从原生结果反推参考。记录镜像、浏览器、Rust、依赖版本和阶段耗时。不能将不同镜像和字体环境下的绝对时间当成同工况提速。真实 GPU、原生输入和系统 IME 需要专机另验，发布负责人在发布前核对，禁止把公开 PR 调度到持久化私有机器。

完整验收和受影响模块验收在 scope 阶段运行 `python tools/ci_evidence.py --preflight`。它检查冻结测试的函数名或文档路径、阶段引用、CSS 批量计划。静态扫描只检查函数短名，不能证明模块路径、条件编译和重复执行次数正确。批量宿主完成后立即校验截图，最终汇总仍按完整测试名、阶段和次数核验实际结果。

[证据检查](../tools/ci_evidence.py)核对本次提交、渲染器、CLI 和测试结果。新增用例可直接加入，删除或改名须审阅并同步基线。失败时先下载对应运行的 verify-desktop 及 verify-projection 产物。windows-fonts.json 记录系统字体摘要、界面语言和区域，无法证明某段文字实际使用的字形。

主线和开发分支由选测计划决定是否执行桌面及跨平台任务。每日 UTC 02:27 和手动 Verification 执行完整回归。发布分支日常推送默认执行 Windows 和 Linux 完整回归。只有同一提交在 72 小时内由本仓库主线推送触发、首次运行通过完整 L3，且能核实全部必需任务时，才复用该运行并复查 Markdown、链接与文档索引。发布分支报告记录原运行编号。主线仍在排队、仅通过局部检查或缺少证据时，发布分支执行全量。趋势图只复用上次成功运行的阶段耗时。版本标签附加 L4 打包和 release 测试。桌面批量验收和投影作业均在独立进程中预热系统字体。保留预热图片，实际场景只执行一次验收。列表投影分别以默认字体和 Calibri 在 1×、1.25×、2× 比例下比较全量与虚拟列表，90 对画面要求逐像素相等。独立重采样只用于诊断。

检查独立报告失败，截图与构建记录归入 `verify-projection`。真实 Inspector 连接、原生输入、IME 和 GPU 仍需专用环境。浏览器默认样例在范围检查中核对当前元素契约、封版样例及像素判定逻辑。锁定字体、语言和 VS Code 的 815 项实际画面比较另在专用 Windows 环境运行。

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

## 视觉验收

对照图及被测图生成前，双方必须显式指定同一字体族、字号、字重、字形和行高，控件也需显式指定。先核验字体文件、实际字面和字符覆盖，不能依赖系统默认值。系统映射和回退测试单独保留原图，像素对照另用两端显式匹配的字体。Windows 本机指定 WARP 配置下，先验证 Segoe UI 常规体和半粗体映射，再执行完整批次。

主线和开发分支的 Scoped feedback 仅表示局部反馈。完整验收以对应提交的 Ruvue Gate 和 reference 为准。

- 本地 Windows 复验时，将 `RUVUE_BROWSER` 指向 `native-goldens.json` 指定版本的 Chrome，并设置 `RUVUE_VISUAL_PROFILE=windows-warp-v1`。完整批次复用 CI 的双宿主凭据核验。未设置配置时仍逐像素比较。
- 本地可显式指定 `RUVUE_LOCAL_WARP=10.0.19041.5794`，严格检查驱动。仅 `drop_shadow_blur` 的 Chrome 初始和复位帧使用原始提交 `2bb67fa5` 的 `fixture.prepare(browser, out, False)` 在该驱动下三个独立进程一致的摘要。原生图、其他帧及 CI 摘要均不变。
- Windows 桌面使用 `windows-warp-v1`。批量绘制与 Gallery 使用 Chrome D3D11 WARP，检查实际设备和光栅化状态。布局场景及独立组件颜色取样保留软件路径，避免同色文字在底色上产生合成噪声。通用字体使用系统 Calibri，明确声明的字体保持原样。保留系统字体哈希、Chrome 版本和原始画面。
- 计算值、布局、交互和状态断言继续独立执行。响应式六个宽度使用[两套 Chrome 记录](../tools/css-compat/responsive-colors.json)精确检查填充与边界。原生对应桌面 Chrome，托管 Chrome 对应托管参考。1024 宽度的 OKLCH 绿色通道分别为 73 和 74，记录实时相等性。Gallery 仍检查 12 帧及 6 个稳定帧，平均绝对误差上限为 1.5。
- [16 对参考帧](../tools/css-compat/native-goldens.json)取自[同版本现场采集](https://github.com/zz-ai-creator/Ruvue/actions/runs/52884247894)。采集作业提供原始数据，不作为封版成功凭证。每次实时渲染，并分别核对源文件、场景、原生 PNG 和 Chrome PNG 的 SHA-256。Chrome 版本与采集记录不符或任一侧摘要变化均阻断。无基准时保留原有逐像素断言。
- 同时检查文字范围、墨迹位置与颜色、控件共同边缘和阴影衰减，保留每帧差异范围、像素数与误差。文字以实际 DOM Range 为准，允许四分之一字号的位置差，其他区域严格比较。控件边缘通道峰值上限 64、平均上限 8。中性阴影峰值上限 4、平均上限 0.5，彩色前景保持相同。通过这些检查不代表 Chrome 与原生逐像素相等。
- 核对所有批量场景的 IR 与生成宿主截图。改动基准须核对原始图片、依赖及独立采集记录，单独评审。环境漂移须明确失败，禁止自动写回。

### 参考帧复核

[同一批次的 Chrome 和原生采集](https://github.com/zz-ai-creator/Ruvue/actions/runs/52884247894)使用 Ruvis 0.2.6 快照 `1fc3828`。原图和场景保存在 [sa12-frames](https://github.com/zz-ai-creator/Ruvue/actions/runs/52884247894/artifacts/18296017987)。采集提交为 `2bb67fa5`，仅用于独立复核。三组文字夹具显式指定 Calibri，提示文字使用标准换行规则。16 张 Chrome 图、操作序列和第三方样式表摘要与原记录一致。下表统计各检查区域的变化像素数，不能推断整幅图相同。正式验收仍同时锁定两端整帧摘要。

| 场景 | 按操作顺序的变化像素 | 独立判断依据 |
| --- | --- | --- |
| validator-hint | 0、106、0 | 校验提示的计算色和原生样式，100 × 32 色块精确，提示文字随状态出现和消失 |
| tabs | 23、23、23 | 差异在 Toggle 文字内。选中后面板标记呈现 1120 个目标色像素，重置后消失 |
| bound-corners | 93、136、93 | Hi 文字与勾选线条有差异，边框始终在文字区外，四角和相邻面板单独核对 |
| siblings-flex | 0、43、86、43 | 变化局限于勾选边缘，单通道峰值 50，颜色计数和状态序列另验 |
| drop_shadow_blur | 670、0、670 | 首个 96 × 96 区域的中性阴影峰值 2，关掉阴影后逐像素相等，其他区块、前景、衰减顺序各自核对 |

## 获取带构建号的 CLI

推送触发的完整桌面验收通过后，Verification 在 Actions 产物中保留已核对摘要的 Windows CLI 30 天。以 Ruvue-0.2.2.123-x86_64-pc-windows-msvc-0123456789ab-r2 为例，前三段是 Cargo 版本，123 是该工作流跨分支递增的运行序号，末尾为提交前 12 位及第 2 次尝试。重试保留构建号。轻量任务不构建 CLI，序号可以不连续。

解压后核对 SHA256SUMS 和 build.json 中的完整提交。产物只证明该桌面阶段使用过此文件，发布仍须核对所有门禁。构建号不改变 Cargo 包版本或可执行文件资源。未发布版本的 CLI 在检出目录之外可能无法从 crates.io 解析配套运行库。
