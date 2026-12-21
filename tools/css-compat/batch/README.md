# CSS 批量验证

面向 Windows 软件渲染的开发和集成验证。开发回放使用 SH 离线协议，集成验收同时检查生成代码与独立 CLI 契约。产品的引擎默认值、RVUI 和 Ruvis 均保持不变。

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
python tools/css-compat/batch/run.py $cli --browser $env:RUVUE_BROWSER --static-rust
python tools/css-compat/batch/run.py $cli --browser $env:RUVUE_BROWSER --seal ./target/release/ruvue.exe
python tools/css-compat/batch/benchmark.py $cli --browser $env:RUVUE_BROWSER
~~~

## 范围与判据

- [清单](../cases.json)登记了 122 组候选验收。112 组合并为 168 个场景，共 1,889 步，含 105 个 Rust 模型、46 个脚本模型、17 个静态模板。无候选 Ruvis 路径时，完整验收沿用注册表范围。all 选择批处理场景。L3 和 L4 由 desktop 调用一次组合验收，另跑协议测试。
- 用同一 Chrome 进程和独立浏览器上下文采集参考结果。开发宿主重放全部场景，脚本默认用 V8。再用独立 QuickJS 宿主重放 46 个脚本场景。需要比较两条原生路径的截图时，脚本以 QuickJS 为基准，其余以原生回放为基准。每轮清除前一次输出，保留参考图和验收证据。
- 生成代码按编译配置分别建程序，每批最多八个 Rust 模块。逐模块装配渲染器能力。Rust 模型用 release 配置，脚本和静态模板使用原有 dev 配置。每次调用启动独立进程，按模块索引执行原始 main。禁止跨模块继承应用或 VM 状态。
- 10 组保持独立。rust 检查库，properties、imports、candidate-properties、candidate-imports 和 warning-capabilities 检查属性、导入和诊断。visual 和 gallery 检查第三方样例，interaction 编译并执行 emit 输出，release 验证独立发布产物。视口宽度为零时仍分别检查两种 CLI 模式的退出码与诊断。
- 对照旧版原始记录可执行 `python tools/css-compat/compare_batch.py <旧版日志目录> <本次run目录>`。完整验收前设置 `RUVUE_CSS_TRACE_RUST=1`，完成后执行 `python tools/css-compat/link_inventory.py target/css-gates`。按实际 rustc 调用分类，分别记录应用链接次数和总编译次数。首次结果需说明依赖缓存状态。
- relations 记录每例的步骤数、编译行为类别及是否有 Chrome 参照。复用全部 32 个场景和 27 份浏览器几何断言。computed 比较布局、计算样式、变量诊断和外部样式文件。独立 check 与 emit 的诊断仍由完整门禁验证。
- 绘制用例复用原模板、样式与 Tab、Space、Space 序列。按原来的三个 96 × 96 区域比较，保留阴影、模糊、换行及裁剪的专项断言。每个独立页面使用新的浏览器上下文。同一批次中 HTML、CSS、视口和输入序列一致的 Rust 和脚本组合共用参考图。跨批次重采。
- 每个场景的源文件和步骤保存在独立目录。准备阶段以同一临时入口分次装入 App.rv 和同目录 CSS，前一份退出后才允许下一份进入。固定编译选项与引擎，按实际生成的 Rust 代码分组。每种兼容宿主只请求 Cargo 一次，热缓存仍须核对。重放期间不经 CLI 或 Cargo。旧原型直接换槽与手写输入的代码已删除。
- 仅使用受信任的仓库夹具。项目依赖、任意原生扩展、多模块、特殊资源和真实桌面输入保持独立验证。遇到无效数据、占用中的入口、错误代次、步骤缺失、卸载错误或像素偏差，批次失败，禁止隐式改用独立进程或替换引擎。

## 证据与计时

输出在 target/css-batch 下，允许通过 --out 选择独占目录。每次生成独立 run 目录。report.json 记录版本、输入与截图摘要、各组构建和重放耗时。trace.jsonl 按宿主和代次记录 PID、输出、VM 平衡和关闭回执。compiler.log 保存编译器诊断。只有 status 为 passed 且范围匹配的报告可用于该轮判断。

benchmark.py 先各预热一次，再交替执行三轮。两边使用相同的 Chrome 参照生成流程及断言。独立模式按场景调用标准开发 CLI，批处理模式只启动一次准备 CLI。比较源码、场景、参考图、步骤结果和实际输出图摘要。复用 Rust 构建跟踪器，热轮出现编译单元或宿主重建即失败。timings.json 保留原始墙钟和中位数。计时包含进程启动、浏览器、输入准备、编译检查、执行、比较和输出。独立进程每例使用稳定入口，使热对照可以充分复用 Cargo 缓存。

该结果只评估相同场景的开发验证，不能推算整个 L3 的加速幅度。基线为 add7451 的验证分级、a7ef3db 的原型与 a3388bb 的软件渲染试点。原候选 L3 为 4,025.758 秒，其中桌面套件 3,330.116 秒。

## BT0–BT5 集成实测

Windows 软件渲染，旧版 5e9dc86，新版 55cb4f9，Ruvis 70b9703。以下为 CSS 候选套件各阶段实测秒数之和，包含新版调试 CLI 构建，不含预先构建的发布 CLI。应用链接是全部链接请求的子集。

| 工况 | 122 组总秒数 | 其中 112 组秒数 | rustc 单元 | 全部链接请求 | 生成应用链接 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 旧版升级 | 3261.253 | 3026.095 | 249 | 248 | 242 |
| 新版模拟升级 | 2047.968 | 1804.547 | 74 | 71 | 55 |
| 旧版热缓存 | 559.407 | 344.344 | 14 | 14 | 1 |
| 新版热缓存 | 344.828 | 132.390 | 3 | 2 | 0 |

旧版升级取 0.2.3 升至 0.2.4 的实测归档。新版以同一 Ruvis 提交的独立检出路径使宿主缓存失效，保留第三方依赖。两轮均有其他进程负载，单次记录只用于判断本机升级成本。热缓存轮保留所有实际失效，旧版 popover-rust 重链一次。新版热缓存仍有 3 个编译单元，含 interaction 的 2 个链接请求。四项属性和导入检查合计 149.87 秒。

四轮按顺序核对 122 个组名，注册表和候选版各 101 项导入、11 项效果，警告分别为 1845、1841，视觉 69，Gallery 12 加 6。两次新版报告均用 compare_batch.py 与旧版升级记录对照，112 组、168 个场景、46 个脚本场景、1889 步通过。覆盖结论限于本套件。

复测时设置 RUVUE_CSS_TRACE_RUST=1，执行 tools/css-compat/verify.py 并指定发布 CLI 和 --browser。每轮保存 target/css-gates 和对应的批跑目录，保留报告内的绝对路径。用 link_inventory.py 读取每轮门禁目录，再用 compare_batch.py 传入旧版门禁目录和新版报告的 batch.directory。不要将整个 L3 的耗时与本表直接比较。
