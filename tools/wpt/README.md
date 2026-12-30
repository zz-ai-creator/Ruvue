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

缓存存在时省略 --fetch。默认使用 V8。--rounds 默认 5，--fresh 额外跑相同顺序的独立进程。报告位于 target/wpt/report-v8.json 和 target/wpt/report-quickjs.json。报告包含逐项断言、失败列表、宿主信息和计时。此工具独立运行，不修改现有 CI 门禁。

## 运行边界

- 使用匹配的 CLI 生成软件 Preview 和离线帧，只替换 Probe.rv 的输入字符串。复用 offline_batch.py 检查进程、代号、关闭及 VM 创建与回收。每个文件独立一代，重复批次交替正反序。另跑无导入 TS、双实例卸载和重挂载夹具。
- 仅给官方 harness 一个没有 document 的导出对象，使其进入 ShellTestEnvironment，并提供真实计时器。将其断言函数导出到当前 VM。测试脚本使用产品暴露的全局对象，测试夹具不提供事件或几何构造器。没有额外 DOM 实现。通过点击挂载后的按钮启动测试。Canvas 样本使用原始 canvas-tests.js，确认 100×50 画布并手动派发 load。
- 完成回调收集 harness 及所有子项状态。场景推进 20 和 300 ms 虚拟时间，250 ms 定时器调用官方 timeout()。单独的未完成反例必须报告超时。未回调、非通过状态、数量偏差、执行异常、跨轮不稳定均失败。外层进程另有真实时间看门狗。超出预算或依赖真实浏览器导航的测试需单独设计。
- 固定清单包括 50 份上游文件。9 份 dom/events 顶层 .any.js 全部原样执行。另 36 份 HTML 只提取唯一内联脚本，使用现有模板及模块，未运行整页。3 份阻塞样本分别依赖 Web IDL、表格文档和 CSSOM 页面布局，另外 2 份为辅助脚本。
- 不覆盖 3D 矩阵、任意 HTML 加载、真实浏览器 Window 与 Worker 组合。额外探索的 DOMMatrix-001 依赖独立辅助函数，DOMMatrix-attributes 需要可写的 3D 矩阵，DOMPoint-matrixTransform-translation-w 需要三维平移。它们未纳入通过清单。

## 行为基线

| 组别 | 文件 | 子测试 |
| --- | ---: | ---: |
| DOM 事件原始脚本 | 9 | 41 |
| 元素 srcElement 夹具 | 1 | 1 |
| DOMRect 与 DOMPoint 内联脚本 | 5 | 126 |
| ImageData 内联脚本 | 13 | 13 |
| 矩形绘制内联脚本 | 17 | 17 |

两引擎分别检查以上 198 项，保留原 181 项。独立本地断言覆盖全局名称、事件重置、有效接收者、异步完成及微任务。image-data.js 锁定输入与回读隔离、空白分配、钳位、负尺寸、画布外透明区域、20,000 字节逐字节往返。像素通道使用二进制缓冲区。此处测量行为与整批耗时，不衡量零拷贝收益。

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
