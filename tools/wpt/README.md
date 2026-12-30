# WPT 兼容性探针

固定 [WPT 版本](https://github.com/web-platform-tests/wpt/tree/70b4854e7f37705a169be05bd59b816d4fc5aeaa)，使用上游原始 testharness.js 的 ShellTestEnvironment。manifest.json 固定每个文件的 SHA-256。仅在审查文件后更新清单，脚本会在真实宿主内执行。上游文件只下载至工作树的 target/wpt/upstream，遵循[上游许可](https://github.com/web-platform-tests/wpt/blob/70b4854e7f37705a169be05bd59b816d4fc5aeaa/LICENSE.md)。

## 复现

在仓库根目录使用 Python 3.12、psutil、curl 和现有桌面 V8 开发环境。Windows x64 的 Cargo home 与 V8 构建目录需同盘。以下示例使用仓库 CI 校验的 Skia SDK。如已配置对应 SDK 可跳过下载。

~~~powershell
$env:RUVUE_CACHE_DIR = "$pwd/target/wpt/cache"
$env:RUVUE_V8_TARGET_DIR = "$env:LOCALAPPDATA/Ruvue/wp-standard-api-bceb9d05"
$env:RUNNER_OS = "Windows"
$env:RUNNER_ARCH = "X64"
$env:RUNNER_TEMP = "$pwd/target/wpt"
$env:GITHUB_ENV = "$env:RUNNER_TEMP/skia.env"
New-Item -ItemType Directory -Force $env:RUNNER_TEMP | Out-Null
python tools/ci_skia.py
if ($LASTEXITCODE) { throw "Skia SDK validation failed" }
$env:SKIA_BINARIES_URL = "file://" + ($env:RUNNER_TEMP -replace '\\','/') + "/ruvue-skia.tar.gz"
cargo build --locked -p ruvue-cli
python -B tools/wpt/probe.py target/debug/ruvue.exe --fetch --rounds 3 --fresh
python -B tools/wpt/probe.py target/debug/ruvue.exe --engine quickjs --rounds 3
~~~

缓存存在时省略 --fetch。默认使用 V8。--rounds 默认 5，--fresh 额外跑相同顺序的独立进程。报告位于 target/wpt/report-v8.json 和 target/wpt/report-quickjs.json。报告包含逐项断言、失败列表、宿主信息和计时。GitHub Actions 在 Web 验收中对两个引擎各执行 3 轮。开发时可重复指定 --group events、--group element、--group inline 或 --group canvas，保留本地控制用例，分组报告单独写入。

## 运行边界

- 使用匹配的 CLI 生成软件 Preview 和离线帧，只替换 Probe.rv 的输入字符串。复用 offline_batch.py 检查进程、代号、关闭及 VM 创建与回收。每个文件独立一代，重复批次交替正反序。另跑无导入 TS、双实例卸载和重挂载夹具。
- 仅给官方 harness 一个没有 document 的导出对象，使其进入 ShellTestEnvironment，并提供真实计时器。将其断言函数导出到当前 VM。测试脚本使用产品暴露的全局对象，测试夹具不提供事件或几何构造器。没有额外 DOM 实现。通过点击挂载后的按钮启动测试。Canvas 样本使用原始 canvas-tests.js，确认 100×50 画布并手动派发 load。
- 完成回调收集 harness 及所有子项状态。场景推进 20 和 300 ms 虚拟时间，250 ms 定时器调用官方 timeout()。单独的未完成反例必须报告超时。未回调、未登记的失败、数量偏差、执行异常、跨轮不稳定均失败。外层进程另有真实时间看门狗。超出预算或依赖真实浏览器导航的测试需单独设计。
- 固定清单包括 51 份上游文件。10 份事件及取消 .any.js 原样执行，38 份 HTML 只执行未修改的内联脚本，另有 2 份辅助脚本。几何与表格查询使用 Probe.rv 的样式与节点，未运行整页。Web IDL 测试仍阻塞。
- 不覆盖 3D 矩阵、任意 HTML 加载、真实浏览器 Window 与 Worker 组合。额外探索的 DOMMatrix-001 依赖独立辅助函数，DOMMatrix-attributes 需要可写的 3D 矩阵，DOMPoint-matrixTransform-translation-w 需要三维平移。它们未纳入通过清单。

## 覆盖与差异

报告的 coverage.links 按 CLI 限定名列出上游与本地文件。映射表示该文件涉及此能力，不能证明该 API 全部行为兼容。dispatch 单列不在挂载 API 索引中的事件类型。unmappedInRun 仅说明本次没有关联用例。分组报告同时列出 skipped 与 blockers，禁止把局部结果当作全量覆盖。超时反例和两项宿主场景不计为上游通过。

manifest.json 固定文件摘要、断言数量和排序后的断言名称摘要。differences.json 只记录新增 dom/abort/event.any.js 中默认取消原因的 DOMException 差异。V8 未提供该全局名称，QuickJS 检查实例身份失败。两个引擎分别核对测试名、失败状态和错误文本，超时、变更、意外通过都会使门禁失败。修复时先复核两个原始报告，再同步移除已解决的记录并更新负例测试及计数。不要扩大豁免到整个文件。

## 行为基线

| 组别 | 文件 | 子测试 |
| --- | ---: | ---: |
| DOM 事件原始脚本 | 9 | 41 |
| Abort 上游差异探针 | 1 | 16（10 通过，6 项已知差异） |
| 元素 srcElement、矩形和查询上下文 | 3 | 6 |
| DOMRect 与 DOMPoint 内联脚本 | 5 | 126 |
| ImageData 内联脚本 | 13 | 13 |
| 矩形绘制内联脚本 | 17 | 17 |

两引擎分别检查以上 219 项。原 203 项必须全部通过。interaction.js 单独验证焦点、选区、滚动、矩形、事件取消和观察器。独立本地断言覆盖全局名称、事件重置、有效接收者、异步完成及微任务。image-data.js 锁定输入与回读隔离、空白分配、钳位、负尺寸、画布外透明区域、20,000 字节逐字节往返。像素通道使用二进制缓冲区。此处测量行为与整批耗时，不衡量零拷贝收益。

升级时逐项审查 revision、文件哈希、脚本依赖、预期子项数量及排除原因。应先在两引擎运行，并单列新失败。不要通过削减清单解决回归。

## 像素传输基准

沿用上方 SDK 与缓存设置，在仓库根目录执行。独立采样时关闭其他编译任务，保持相同构建配置。

~~~powershell
cargo build --locked -p ruvue-cli
cargo build --locked -p ruvue --example bitmap_transfer
python -B tools/wpt/pixels.py target/debug/ruvue.exe target/debug/examples/bitmap_transfer.exe
~~~

输出 target/wpt/pixels.json。Surface 用 5 个进程，每进程预热 3 帧、计时 30 帧，报告 1920×1080 提交到转换完成的每帧均值中位数，排除生产者分配。地址检查截止到 Ruvis 接收 Vec，分块预乘仍有内部复制。

双引擎分别使用 3 个进程。每进程预热 2 轮、计时 6 轮，末轮独立计数。每轮执行 3 次 100×50 上传和读回。报告各进程每次往返中位耗时的中位数。计数要求 0 次大字符串、6 次二进制调用、6 次 JS 缓冲区身份一致。它们不代表 VM 内部 memcpy 次数。Windows 记录进程峰值工作集，其他平台采样 RSS。记录构建文件哈希用于区分旧产物。仅校验行为和复制边界，不把机器相关的毫秒数作为硬门禁。

## Canvas 命令传输

执行 python -B tools/wpt/commands.py target/debug/ruvue.exe。每个引擎、每种提交方式各用 3 个进程。每进程预热 2 轮、计时 6 轮，最后独立计数。每轮在 100×50 画布上绘制 128 个 2×2 矩形，计时结束后校验覆盖区及相邻透明列的 RGBA。计时包含等待宿主返回的时间。

输出 target/wpt/commands.json。samples 依次是毫秒、跨 VM 的矩形 JSON 字符串数、数字入口调用数、JSON 的 ASCII 字节数。旧绑定每次把命令字符串转为 Rust String。统计不含实例令牌、VM 内部复制、数值转换或 Skia 像素操作。复现旧数据时，在旧工作树放入相同的 Commands.rv 和 commands.py，使用对应 CLI 和宿主并加 --baseline 写入 commands-before.json。两个工作树各用独立宿主缓存。

canvas-batch.js 覆盖混合命令、顺序、非法尾部和数量限制。扩展断言不计入上游 WPT 数量。

## CSS 等价测试和增量基准

运行 `python -B tools/wpt/css-reftest.py target/debug/ruvue.exe --browser <Chrome路径>`。安装 Pillow、Playwright 和 psutil 后使用已有开发宿主配置。脚本在 target/wpt/css 生成四组独立的 HTML 匹配测试、参考页及 App.rv，覆盖颜色、间距、外边距、内边距和重置。Chrome 复用一个进程，每页独立创建。参考页使用绝对定位，测试页使用 Flex。两页与 Ruvue 的 160×96 RGB 必须逐像素相同。这些本地用例不计入上游 WPT。实际增量事务与完整重载的像素等价、拒绝回滚及焦点由 tools/check-watch-transaction.py 单独验证。

在 PowerShell 中构建测试程序后，把 Cargo 输出的测试可执行文件路径传给驱动。不同版本应分别使用独立的 Cargo 构建目录，并确认测试程序的计数断言。

```powershell
$env:CARGO_PROFILE_TEST_OPT_LEVEL = '2'
cargo test --locked -p ruvue-backend-ruvis --lib --no-run
python -B tools/watch-increment.py <测试可执行文件> target/watch-increment.json
```

每种规模分别生成连续重复和交错两种模板，仅切换一个节点的背景色。每组运行三个进程，各预热两次、计时七次，报告进程内中位数的中位数。compile_us 包含源码读取和编译，prepare_us 是 watch_frame 结构检查与绘制表准备，total_us 从编译到生成差量，均不含写文件、宿主应用、重绘或首次完整快照编码。peak_bytes 包含冷启动和首次快照，Windows 读取峰值工作集，其他平台采样 RSS。

node_encodings 在序列化节点字段时逐行计数，包含窗口根节点，不代表任意内存复制。稳定改色必须得到非空局部补丁、共享结构修订且节点编码为零。重放旧版时使用同一测试及计数器，将共享断言换为旧版的根节点加子节点计数。计时用于同机比较，不设置跨机器绝对耗时门槛。

## Canvas 提交及整帧测试

css-reftest.py 还会运行 TS/V8 和 JS/QuickJS 交互夹具。每个引擎连续提交四帧，依次覆盖全幅填充、两角更新、负缩放局部清除和重绘。Chrome 执行同一组绘制命令。逐像素比较完整的 160×96 Canvas 显示区域，排除下方的宿主按钮。该测试与上游脚本分开计数。

在与 vendor/README.md 修订一致的 Ruvis 工作树执行以下构建。使用 Cargo 输出的测试程序绝对路径，保留与构建相同的 ICU 数据文件和运行环境。再回到 Ruvue 执行第二条命令。

```powershell
cargo test --locked -p ruvis --features ui,animation --lib --no-run
python -B tools/wpt/canvas-scene.py <Ruvis测试程序> target/canvas-scene.json
```

每种分辨率和场景使用独立进程。CPU Scene 的输出分辨率为 1920×1080、2560×1440、3840×2160。scaled 使用 1.5 倍显示比例，较小的 Web 位图按逻辑尺寸取整到整数像素。每进程预热三帧，记录后续十一帧的绘制、提交、软件合成和整帧耗时中位数。整帧结束于 Scene.render，计时不包含进程启动、VM、窗口交换、GPU 上传或显示器刷新。Windows 记录峰值工作集，其他平台采样 RSS。

snapshots 为新增不可变快照次数。snapshot_bytes 取自 CanvasStats.buffer_bytes 的增量，仅在这里的即时位图负载下代表快照分配。row_bytes 是同步到独占场景位图的实际行复制字节数。二者均不含 Skia 内部存储。旧版对比使用相同的测试函数和行复制计数器，移除仅针对新版的复制上限断言。

连续局部写入仅在上次提交的图像身份仍有效时使用范围提示。最多保留八个区域，更多分散写入可能扩大合并范围。不同画布、任意路径和无法证明范围的操作重新比较位图。缩放拉伸包含双线性采样邻域，其他映射保守刷新。首帧、仍被共享的旧快照和整幅改色仍可能涉及全图复制。

### 解码与纹理所有权

本地图片工作线程和同步 CSS 背景各自使用 32 MiB 的 ImageCache。版本键命中时复用 Image，未命中时才读取并解码。两个缓存间的同源图片仍可能分别解码。同步背景不等待异步解码线程。Skia 留存绘制通过 shared_bitmap 持有不可变 Image，独占更新前释放关联录制。可变借用位图的录制仍需要独立快照。该机制不保证跨 GPU 上下文共享纹理，软件测试也不推断显存复制次数。

## 复制门禁与性能趋势

使用 `python -B tools/wpt/performance.py target/debug/ruvue.exe` 运行常规 Web 门禁。追加 `--extended` 同时测量四组增量编译和十五组 CPU Scene。Cargo 从锁定工作区构建现有测试程序。脚本依据 Cargo 返回的路径启动进程，直接调用 Scene 时保留 ICU 校验所需的清单环境。用 `python -B tools/wpt/test_gates.py` 检查差异及回退反例。

- 增量 Web 和桌面 Web 分片均复用现有离线宿主。Surface 的生产方地址变化必须为零。双引擎像素计数轮要求零大字符串、六次二进制传输和六次缓冲身份一致。128 个矩形分别要求 128 次和 1 次数字入口调用，命令 JSON 字节数为零。
- 每日、手动完整验收和发布增加扩展组。检查增量节点编码为零、补丁非空、每个 Scene 稳态样本无新快照且行复制量与场景一致。首帧、GPU 传输及 VM 内部复制不在这些计数范围。
- Actions 上传 target/wpt 下的原始记录和 trend.md。每日任务在 target/web-trend/history.json 保留最近 30 次记录，按机器、工具链和负载配置选择最近可比样本。没有可比记录时显示横线。时间及峰值内存只作趋势观察，不作为跨机器硬门槛。已冻结的 Web API 范围不因差异探针改变。
