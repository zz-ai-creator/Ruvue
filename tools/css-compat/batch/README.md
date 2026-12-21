# CSS 批量验证

面向 Windows 软件渲染的开发验证。首批沿用 SH 离线协议，保留独立 CLI 和静态发布门禁。产品的引擎默认值、RVUI 和 Ruvis 均保持不变。

## 运行

从仓库根目录启动。需要 Python 3.12、Pillow、Playwright、psutil、Chrome、Rust 和项目开发环境。首次运行 relations 中的 modal 场景前，在 tools/css-compat 下按锁文件执行 npm ci。每个工作树独占可写的 Cargo 和宿主缓存目录。Windows 的 V8 构建目录与 Cargo 注册表放在同一驱动器。RUVIS_PATH 指向与对照组相同的干净工作树，RUVUE_DEV_ROOT 指向本仓库。

~~~powershell
$env:RUVUE_BROWSER = "$env:ProgramFiles/Google/Chrome/Application/chrome.exe"
$env:RUVUE_DEV_ROOT = (Get-Location).Path
./tools/verify.ps1 -Level L1 -CssCase grid_lines
./tools/verify.ps1 -Level L1 -CssCase relations/paths,computed
./tools/verify.ps1 -Level L1 -CssCase all
~~~

L1 同时跑 CSS 单元测试。有现成的 debug CLI 时可直接调用批跑工具，省去外层 Cargo 检查。使用 release CLI 会失败。以下示例适用于自定义 CARGO_TARGET_DIR。

~~~powershell
$cli = Join-Path $env:CARGO_TARGET_DIR debug/ruvue.exe
python tools/css-compat/batch/run.py --list
python tools/css-compat/batch/run.py $cli --browser $env:RUVUE_BROWSER --case grid_lines --case grid_lines-script
python tools/css-compat/batch/run.py $cli --browser $env:RUVUE_BROWSER
python tools/css-compat/batch/run.py $cli --browser $env:RUVUE_BROWSER --engine quickjs --script-only
python tools/css-compat/batch/benchmark.py $cli --browser $env:RUVUE_BROWSER
~~~

## 范围与判据

- [清单](../cases.json)与122 组封版命令逐项校验。42 组适用批处理，展开为 73 个场景、646 步。其余 80 组独立执行，包括新增的七组 Ruvis 0.2.4 候选检查。all 指全部批处理场景。L3、L4 保留完整套件，再核对批量模式和独立 QuickJS。脚本默认 V8。17 个脚本场景含一个自动生成模型的无脚本模板。
- relations 记录每例的步骤数、编译行为类别及是否有 Chrome 参照。复用全部 32 个场景和 27 份浏览器几何断言。computed 比较布局、计算样式、变量诊断和外部样式文件。独立 check 与 emit 的诊断仍由完整门禁验证。
- 绘制用例复用原模板、样式与 Tab、Space、Space 序列。按原来的三个 96 × 96 区域比较，保留阴影、模糊、换行及裁剪的专项断言。每个独立页面使用新的浏览器上下文。同一批次中 HTML、CSS、视口和输入序列一致的 Rust 和脚本组合共用参考图。跨批次重采。
- 每个场景的源文件和步骤保存在独立目录。准备阶段以同一临时入口分次装入 App.rv 和同目录 CSS，前一份退出后才允许下一份进入。固定编译选项与引擎，按实际生成的 Rust 代码分组。每种兼容宿主只请求 Cargo 一次，热缓存仍须核对。重放期间不经 CLI 或 Cargo。旧原型直接换槽与手写输入的代码已删除。
- 仅使用受信任的仓库夹具。项目依赖、任意原生扩展、多模块、特殊资源和真实桌面输入保持独立验证。遇到无效数据、占用中的入口、错误代次、步骤缺失、卸载错误或像素偏差，批次失败，禁止隐式改用独立进程或替换引擎。

## 证据与计时

输出在 target/css-batch 下，允许通过 --out 选择独占目录。每次生成独立 run 目录。report.json 记录版本、输入与截图摘要、各组构建和重放耗时。trace.jsonl 按宿主和代次记录 PID、输出、VM 平衡和关闭回执。compiler.log 保存编译器诊断。只有 status 为 passed 且范围匹配的报告可用于该轮判断。

benchmark.py 先各预热一次，再交替执行三轮。两边使用相同的 Chrome 参照生成流程及断言。独立模式按场景调用标准开发 CLI，批处理模式只启动一次准备 CLI。比较源码、场景、参考图、步骤结果和实际输出图摘要。复用 Rust 构建跟踪器，热轮出现编译单元或宿主重建即失败。timings.json 保留原始墙钟和中位数。计时包含进程启动、浏览器、输入准备、编译检查、执行、比较和输出。独立进程每例使用稳定入口，使热对照可以充分复用 Cargo 缓存。

该结果只评估相同场景的开发验证，不能推算整个 L3 的加速幅度。基线为 add7451 的验证分级、a7ef3db 的原型与 a3388bb 的软件渲染试点。原候选 L3 为 4,025.758 秒，其中桌面套件 3,330.116 秒。
