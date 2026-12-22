# Ruvue 验证分级与复验

在仓库根目录使用 PowerShell 7、Python 3.12 和项目 Rust 工具链。先用 `-Plan` 查看实际命令。默认 L1 只跑定向验证。显式 `-Level Core` 保留格式、依赖边界、编译器与后端全特性、严格 Clippy、工作区和独立 CLI 配置。原有 `-Native` 与 `-WebParity` 可叠加。

| 责任人 | 入口 | 范围 |
| --- | --- | --- |
| 开发 | `./tools/verify.ps1 -Level L0` | 格式和工作区静态检查 |
| 开发 | `./tools/verify.ps1 -Level L1 -Base main` | Git 直接改动的包 |
| GitHub 草稿 PR | `./tools/verify.ps1 -Level L2 -Base main` | 反向依赖闭包、严格检查、适用的视觉验证 |
| GitHub 集成 | `./tools/verify.ps1 -Level L3` | Core、默认特性 Clippy、所有 CLI 忽略项、Chrome、独立 V8、网络图片、运行时探针、事件联编、CSS 与 Web 封版、Rust 热构建 |
| GitHub 发布 | `./tools/verify.ps1 -Level L4` | L3、离线打包演练、release 工作区测试。另附跨平台与真机证据 |

`-Base` 应指定任务起始提交。计算合并基点到工作树的差异，包括暂存、删除、移动两端和未跟踪文件。省略基点只看本地未提交差异。本地 L1 遇到未知影响、空集合、清单和共享边界时停止并要求显式选择包或用例。L2 独立命令遇到这些情况会升级 L3，只在完整环境执行。独立 V8 工程依赖 runtime 与 QuickJS，L2 闭包触及任一即升级。`-Package` 和单独指定的 `-Case` 用于定向复现，交付时由 CI 按基点重选。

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

### 开发和合入

1. 日常开发提交后附 SHA、CI 链接和待验项即可返回。合入、发布或明确要求验收时等待结果。CI 失败不触发本地全量。开发时运行 L0 或明确范围的 L1。用户要求只跑云端时，连定向测试也交由 Actions。在 PR 描述中提供仍需验证的行为。
2. 草稿 PR 的 affected 作业在 GitHub 合并提交上按基点运行 L2，包括反向依赖、严格 lint 和适用的浏览器对照。未知影响跑 Core、浏览器稳定性和像素对照、独立 V8，必须在合入前通过 L3。草稿只提供反馈，不能作为准入凭据。
3. 审阅后可将多项改动合为一个候选。使用 `python tools/ci_batch.py --base BASE_SHA 12@HEAD_SHA_12 15@HEAD_SHA_15`，将示例编号和所有 SHA 替换为已审阅的 40 位实际值。预览只写 Git 对象。加 `--publish` 再次确认远端引用并推送新候选分支。脚本从 origin 读取 main 和 PR 的 head，按给定顺序构造双亲提交，遇到冲突、重复或旧引用停止，不切换工作树。单项可直接用原 PR。
4. 将目标为 main 的候选 PR 标记为 ready，触发合并结果的 L3。候选包含的提交、基点或合并树改变时，更新候选重新验证。失败先看报告，必要时按原审阅顺序拆批。合入只用普通合并提交，保留各来源历史。合入后核实原 PR 已包含在主线，再清理临时分支。
5. 仓库所有者在 Settings → Rules → Rulesets 导入 [主线规则](../.github/ruvue-main.ruleset.json)。启用严格最新基点、禁止直推、删除和强推，要求 GitHub Actions 的 `Ruvue Gate` 和 `reference`。前者汇总范围规划、Windows 桌面和两种便携平台，后者验证双语文档、Web、CSS 和编辑器。认证状态以 GitHub 的实际规则与当前候选检查为准。无可用 Runner、跳过必需作业或缺少证据时禁止合入。信任有写权限的维护者。检查名称与应用绑定不会阻止改写工作流本身，工作流、基线及测试变更须单独审阅。

跨平台任务在 Ubuntu 和 macOS 15 ARM64 上运行 Web、CSS、解析器和视图四库测试。每日、发布分支和版本标签额外运行 `macos-latest`。两次默认 macOS 排队因容量不足取消后，[固定镜像复验](https://github.com/zz-ai-creator/Ruvue/actions/runs/50993663424)在合并提交 `e41d9c1` 通过 82 项，零忽略。独立复验不能代替 PR 门禁。

### 证据与运行环境

[工作流](../.github/workflows/verification.yml)在一次性托管 Windows 虚拟机取干净的固定 Ruvis 提交。使用已安装的 Chrome 并保留每次连续五帧稳定性及实时差异报告。托管 Windows 使用软件光栅化。Groups 的 18 组八点 RGB 和 Edges 的 8 组整图 RGB 使用[两份独立 Chrome 基准](../tools/ci-chrome.json)。原生输出逐字节对应原桌面封版的 Chrome 数据，托管 Chrome 对应 Windows 运行器的独立采集。两边均按 SHA-256 精确检查。两者同时漂移至相同值仍失败。其他场景的判断方式见下文。报告的 `comparison=dual` 表示双基线验收，`liveEqual` 单列实时相等性。不得将双基线通过报告为跨环境零差异。任何基准更新必须独立检查 Chrome 原始证据、夹具、浏览器及渲染路径，禁止从原生结果反推参考。记录镜像、浏览器、Rust、依赖版本和阶段耗时。不能将不同镜像和字体环境下的绝对时间当成同工况提速。真实 GPU、原生输入和系统 IME 需要专机另验，发布负责人在发布前核对，禁止把公开 PR 调度到持久化私有机器。

基线来自封版提交 `d52c0cc`，含 22 个 L3 阶段、各阶段通过的 Rust 测试名称与次数、122 个 CSS 组、168 个批量用例和独立 QuickJS 子集。工具对比同一合并 SHA、Ruvis 版本、CLI 和批量回执摘要。额外核对独立探针和场景摘要。桌面与列表投影作业统一固定 Ruvis `v0.2.6` 对应的 `f338f5b`。默认宿主锁定同版注册表包。列表投影在独立进程用无关字母表预热系统文字渲染，保留三张预热图。随后另起宿主，在默认字体及固定 Calibri 两组下，分别覆盖 1×、1.25×、2× 全量与虚拟化 RGB 对比。90 对截图均需尺寸正确、逐像素一致，并核实字体确实改变了渲染结果。在原宿主完成内存及百万行离屏恢复验证。差异触发同环境独立进程采样，仅作诊断，首次差异始终阻断。[同机重复采样](https://github.com/zz-ai-creator/Ruvue/actions/runs/50975752859/job/157372148547)中，完整列表自身在三种缩放比例均出现首次渲染差异。[三机预热实验](https://github.com/zz-ai-creator/Ruvue/actions/runs/50976737892)的 270 对全图一致。未确定渲染器内部成因。历史桌面 L3 使用 `70b9703`，P11 原记录使用 `58cead8`。历史记录保留用于对照，不能代替本版验收。新增用例允许通过，删除或改名须在独立评审后更新基线。下载 verify-desktop 下的报告排查失败。桌面作业附带 windows-fonts.json，记录 Windows 系统字体文件摘要、界面语言和区域。该清单只能用于核对环境，不能证明某段文字实际选中了哪个字形。灰度分支在草稿阶段额外执行 CSS 定向样本、列表投影、桌面全量及跨平台任务，仅提供反馈。

[首次灰度](https://github.com/zz-ai-creator/Ruvue/actions/runs/50944406265)在同一合并提交 `021ca1e` 上并行测量。两台独立的托管 Windows 虚拟机中，CSS 定向样本耗时 25.741 秒，桌面 L3 耗时 3654.226 秒，22 个阶段通过 21 个，在批量样例 validator-hint 失败。时间均取自阶段报告，未计入排队和环境准备。历史本机 `d52c0cc` 热运行 L3 为 1497.179 秒。硬件、缓存和执行范围不同，不能据此换算全量提速比例。[批量诊断](https://github.com/zz-ai-creator/Ruvue/actions/runs/50955420377)发现 15 个场景存在差异，[单组诊断](https://github.com/zz-ai-creator/Ruvue/actions/runs/50954759557)另发现 Responsive 和 Gallery 两组差异。维持实时对照和原阈值，在匹配环境复验通过前禁止合入。

主线、发布分支、每日 UTC 02:27 和手工触发保留完整桌面和 Linux/macOS 纯库回归。每日只复用上次成功运行的阶段耗时做趋势对照。版本标签附加 L4 打包和 release 测试。尚未进入默认分支的配置不会接管每日任务。

[独立预热实验](https://github.com/zz-ai-creator/Ruvue/actions/runs/50992965445)使用无关的字母表在单独进程中绘制 Arial、Consolas 和默认字体。随后两个 Rust 宿主的编辑器两帧及段落三帧逐像素相同。[批量对照实验](https://github.com/zz-ai-creator/Ruvue/actions/runs/50992825995)的 10 个场景也通过了 IR 与生成宿主的原始帧摘要检查。GitHub 桌面批量验收和投影作业共用预热代码，保留预热图并只对实际样例执行一次验收，任何差异仍会阻断合入。

投影作业复用同一份 CLI，另行验证编辑器声明和诊断、选区、千行导航、行内双向排版及段落换行，并构建 Rust 和 QuickJS 两个 Inspector 调试宿主。检查独立报告失败，截图与构建记录归入 `verify-projection`。真实 Inspector 连接、原生输入、IME 和 GPU 仍需专用环境。浏览器默认样例在范围检查中核对当前元素契约、封版样例及像素判定逻辑。锁定字体、语言和 VS Code 的 815 项实际画面比较另在专用 Windows 环境运行。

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

普通草稿按影响范围运行。用于验证 CI 的 `codex/ci-pilot-*` 草稿另跑完整 L3 和跨平台任务，结果仅为草稿反馈。转为正式 PR 后对合并提交重新执行强制门禁。所有回归交给 GitHub 时，本地只编辑及读取证据。

- Windows 桌面使用 `windows-warp-v1`。批量绘制与 Gallery 使用 Chrome D3D11 WARP，检查实际设备和光栅化状态。布局场景及独立组件颜色取样保留软件路径，避免同色文字在底色上产生合成噪声。通用字体使用系统 Calibri，明确声明的字体保持原样。保留系统字体哈希、Chrome 版本和原始画面。
- 计算值、布局、交互和状态断言继续独立执行。响应式六个宽度使用[两套 Chrome 记录](../tools/css-compat/responsive-colors.json)精确检查填充与边界。原生对应桌面 Chrome，托管 Chrome 对应托管参考。1024 宽度的 OKLCH 绿色通道分别为 73 和 74，记录实时相等性。Gallery 仍检查 12 帧及 6 个稳定帧，平均绝对误差上限为 1.5。
- [16 对参考帧](../tools/css-compat/native-goldens.json)取自[同版本现场采集](https://github.com/zz-ai-creator/Ruvue/actions/runs/50972006221)。采集作业提供原始数据，不作为封版成功凭证。每次实时渲染，并分别核对源文件、场景、原生 PNG 和 Chrome PNG 的 SHA-256。Chrome 版本与采集记录不符或任一侧摘要变化均阻断。无基准时保留原有逐像素断言。
- 同时检查文字范围、墨迹位置与颜色、控件共同边缘和阴影衰减，保留每帧差异范围、像素数与误差。文字以实际 DOM Range 为准，允许四分之一字号的位置差，其他区域严格比较。控件边缘通道峰值上限 64、平均上限 8。中性阴影峰值上限 4、平均上限 0.5，彩色前景保持相同。通过这些检查不代表 Chrome 与原生逐像素相等。
- 核对所有批量场景的 IR 与生成宿主截图。脚本分别检查 V8 和 QuickJS 的每张截图与生成宿主一致。改动基准须核对原始图片、依赖及独立采集记录，单独评审。环境漂移须明确失败，禁止自动写回。

### 参考帧的首次复核

[同一批次的 Chrome 和原生采集](https://github.com/zz-ai-creator/Ruvue/actions/runs/50972006221)使用 Ruvis 0.2.5。0.2.6 沿用同一批严格参考摘要，需在新版本上重新通过所有检查。原图和逐帧描述保存在 [live-review](https://github.com/zz-ai-creator/Ruvue/actions/runs/50972006221/artifacts/17510983958)。采集使用的验证代码为 `a1c3dbf`，临时作业提交为 `63fe618`。下表统计各检查区域的变化像素数，不能推断整幅图相同。原生与浏览器各自的整帧摘要均需保持不变。

| 场景 | 按操作顺序的变化像素 | 独立判断依据 |
| --- | --- | --- |
| validator-hint | 0、123、0 | 校验提示的计算色和原生样式，100 × 32 色块精确，提示文字随状态出现和消失 |
| tabs | 238、238、238 | 差异在 Toggle 文字内。选中后面板标记呈现 1120 个目标色像素，重置后消失 |
| bound-corners | 99、133、99 | Hi 文字与勾选线条有差异，边框始终在文字区外，四角和相邻面板单独核对 |
| siblings-flex | 0、34、68、34 | 变化局限于勾选边缘，单通道峰值 32，颜色计数和状态序列另验 |
| drop_shadow_blur | 672、0、672 | 首个 96 × 96 区域的中性阴影峰值 2，关掉阴影后逐像素相等，其他区块、前景、衰减顺序各自核对 |
