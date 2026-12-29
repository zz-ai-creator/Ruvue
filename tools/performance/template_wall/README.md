# Ruvue 超大模板渲染基准

这里测量单个原生 Rust 视图在不同节点与 CSS 规模下的编译、首帧和更新成本。生成器直接写出每个 `window`、`div`、`button` 和 `text` 标签，使用 Ruvue 的 scoped CSS、动态 class、插值与事件。每个柱状图由四个真实元素组成。整个矩阵在离屏表面一次性可见，无循环指令、虚拟化、外部 UI 库、网络请求或脚本虚拟机。

## 运行

使用 Python 3.11+、本仓库的 Rust 工具链及与 `ruvue-build` 版本匹配的 Ruvis 源码。开发版使用相邻的 `../Ruvis-current`，运行前校验快照文件清单并记录清单摘要。参数可以指向该仓库根目录或其中的 `crates/ruvis`。在 Ruvue 仓库根目录运行以下命令，各次使用新的输出目录。

```powershell
python -B tools/performance/template_wall/test_wall.py
python -B tools/performance/template_wall/run.py --generate-only --out target/wall-source
python -B tools/performance/template_wall/run.py --out target/wall-run --ruvis ../Ruvis-current
```

工具只使用 Python 标准库。默认以 Release 单任务编译两个独立 Cargo 包，使用输出目录下的 `target` 或环境变量 `CARGO_TARGET_DIR`。宿主仅在自己的 Cargo 构建目录插入计时和离屏入口，生成代码的锚点变化会使构建失败。框架和产品宿主保持原样。

已有**同一份源码、工具链和依赖**构建的测量程序时，可以指定 `--bin-dir` 复测。程序检查小样本的 RVUI 字节和各组生成的宿主源码，记录可执行文件 SHA-256。更改框架、探针或依赖后请重新构建。小样本检查无法证明所有运行时代码相同。

```powershell
python -B tools/performance/template_wall/run.py --out target/wall-next --ruvis ../Ruvis --bin-dir target/wall-run/target/release --rows 2 10 40 --runs 2 --samples 10
```

`--rows` 接受不重复的行数，范围 1 至 128。每行 40 格，每格 7 个显式标签与 2 个绑定。增加行数会同时增加像素面积和节点数。128 行是生成器上限，实际可运行规模受内存、文档与渲染器限制。首次检查建议用 `--rows 2 --runs 1 --samples 2`。大场景请避免其他编译、计时或高负载任务。

## 对照设计

| 组别 | 模板 | CSS | 目的 |
| --- | --- | --- | --- |
| wall-N | 每个部件包含独立类名与共享类名 | 每格另写 7 条规则 | 观察实际大源码开销 |
| short-N | 与同尺寸 wall 的模板字节相同 | 按共享类描述相同样式 | 单独改变样式表 |
| shared-N | 去掉独立类名，保留同样的节点 | 与 short 的样式表字节相同 | 观察复用类名的影响 |

默认测 2、10、40 行，后两种对照仅跑所选最大行数。40 行有 1,600 格、6,400 根柱、3,200 个绑定。大表主要使用简单类选择器，另有后代、组合类和按下状态。此基准不能代表全部 CSS 语法或独立复杂选择器的性能。

## 读数

- `compiles.compile_us` 是读取并编译组件到生成动态视图和 Rust 宿主源码的时间。分项为 `lower_us`（含前端与 Ruvis 降级）、`encode_us`（RVUI 编码）与 `host_us`（宿主生成和能力适配）。不计 Cargo、rustc、子进程启动、Ruvis 检出核验和产物落盘。
- `mounts.total_us` 从读取 RVUI 到首次稳定的 CPU 绘制结束，含 `install_us` 读取和解码。每次开新进程，文件系统缓存可能已预热。
- `one` 只改第一格文字，`batch` 用两个 Rust 字符串驱动所有文字，`tone` 用一个布尔值切换所有单元格及其后代文字的样式。该场景测量绑定扇出，不能外推独立数组元素的传输成本。
- 真实按钮分别接收 Down 和 Up。汇总的交互 `total_us` 从 Up 分发前到工作队列清空、最终状态绘制完成。原始记录保留 Down 和中间帧数量。不含系统消息排队、按住时长、校验、合成器或显示器扫描输出。
- `arrival_us` 从该次事件开始到最后一次非空 `Scene::apply` 入口。它包括前序工作及可能的中间帧。每次释放的 `after_arrival_us` 为从这个入口到完成绘制的间隔。`apply_us` 累计调用内部耗时，`layout_us` 与 `paint_us` 累计各帧的 Ruvis 统计。`sync_us`、`style_us`、工作线程耗时等可能重叠，请勿直接相加。详细分项来自单独的跟踪进程。
- 使用真正的 Release 原生宿主与动态 RVUI 加载路径、1× 软件离屏绘制。默认静态嵌入的 Release 应用、桌面呈现、GPU、JS、浏览器 CSS 和完整发布门禁需要分别验证。

## 验证与产物

校验进程和计时进程分离。先对各组采集初始、单格、全部文字和全部样式的 RGB 与无损 PNG。逐格检查更新范围、背景、柱形颜色及高度。相同尺寸的对照组在这四种状态下必须整幅 RGB 一致。每次按下和释放后校验挂载的 A/B 数量和矩阵区域像素摘要，避免焦点样式掩盖无效更新。每组还必须恢复初始状态。

主表关闭详细跟踪，保留事件和提交计时、完帧检查。每轮正序或反序运行，每个用例重新编译并分别启动普通与详细跟踪两个进程，下一轮交换两者顺序。两种模式共用二进制文件和视图。每个操作在每个进程先预热两次，再取正偶数个样本。汇总保留中位数、最近秩 P95 和最大值。首帧和编译的样本数通常很少，只宜看单次或中位数。详细跟踪数据在 `trace` 和 `*-trace.json` 中，包含同步次数、节点规划数、回退原因、布局和绘制等。普通进程未启用的跟踪字段会显示 0 或短横线。布局次数（`passes`）和布局、绘制分项只读取 `trace` 组。

`config.json` 记录环境与程序摘要，`results.json` 仅在全部通过后生成。各组目录包含 `src/App.rv`、`input.json`、`host.rs`、`view.rvui`、原始计时和四个状态的画面。输出目录包含大型生成物，请留在构建目录中。


## 局部失效回归

先在修改前运行完整基准并保留输出和 `rv-wall-host`。复制旧程序到独立位置，防止共用构建目录时被覆盖。然后用新源码构建同配置宿主。以下示例假定旧输出在 `target/wall-before`，新程序在 `target/wall-after/target/release`。Windows 使用带 `.exe` 的文件名。

```powershell
python -B tools/performance/template_wall/compare.py --input target/wall-before --before target/baseline/rv-wall-host.exe --after target/wall-after/target/release/rv-wall-host.exe --out target/wall-compare --samples 10
python -B tools/performance/template_wall/check_invalidation.py --bin-dir target/wall-after/target/release --out target/wall-invalidation
```

`compare.py` 校验旧宿主摘要、每个源文件与视图的摘要，并用同一个种子检查两版宿主。只适用于 RVUI 兼容且基准协议相同的两版代码。先对旧宿主、新宿主的全量路径和默认路径检查节点数、状态摘要和四幅归档 RGB。再逐字节比较新宿主两条路径的完整像素，包括工具栏、按下、释放和恢复。每组保存 13 个画面摘要，原始像素在核对后清理。单格操作规划超过 20 个节点或误走全量时失败。`--verify-only` 可只跑验证。

计时轮次关闭跟踪与截图，复用同一组已编译的视图。第一轮依次运行旧版和新版，第二轮倒转案例与宿主顺序。每种操作在每个进程预热两次，再取 `--samples` 个样本。重放只衡量挂载和交互。内存、编译和详细跟踪需要独立测量。

`check_invalidation.py` 另测邻接与后续兄弟、深层后代、按下、位置、焦点、隐藏、宽度、条件结构和 `:has()`。每条规则都须造成可见差异。兄弟选择器只给第一个单元格绑定动态类。条件结构要求走全量回退。固定树中的 `:has(.bright)` 与 `:has(> .bright)` 分别按后代和直接子元素核对。另测子元素、后代和过滤列表的排名。单格变体还要求排除无关行。链式 `:has(> .row > .bright)` 等无法确定范围的选择器仍走全量回退。

固定树还会在挂载时检查普通文字和实色面板的样式变体。只有布局、交互、装饰等属性保持一致，且绑定仅涉及直接文字和简单类名时，才可复用现有属性，合并提交文字与颜色。类名和文本同时更新事件文档。相关兄弟和祖先、控件命名、继承行内样式、动画、热编辑等继续使用完整属性比较。`planned` 包括两条路径的节点，`styled` 只统计真正重建的样式。跟踪的样式耗时包括直接比较和准备视觉更新，不包含后续 Ruvis 绘制。

对照用例还验证边框、透明度、字号和字距、大小写、局部字号与整批颜色混合变化。纯视觉参考场景保留所有节点和按钮的实际变更数，只有交互反馈需要重建样式。正确性以逐像素、语义与状态检查为准，耗时另测。

诊断时可在启动宿主前设置 `RUVUE_FORCE_FULL_SYNC=1`，强制每次同步使用完整规划器。它不强制后端重绘整张表面。另设 `RUVUE_NATIVE_FULL=1` 可核对原生全量投影。诊断后清除变量。未设置时，固定树按标量依赖和交互路径更新，已支持的列表继续使用原有路径。无法证明结构、选择器或关联关系可局部处理时进行完整规划。窗口尺寸、主题和开关变化会使固定树索引重建。

## 双后端联合复测

固定同一批编译视图、组件身份和宿主协议。分别保留旧前端与 P0–P3 前端在原软件后端上的程序。另在独立目录冻结候选 Ruvis、Skia 的离线资源和已验证的宿主锁文件。候选使用 CPU、ui 和 skia-bundle。编译器使用与基线相同的稳定接口，候选源码仅用于独立宿主的链接。需要验证两版宿主的种子视图完全相同。

`stage_joint.py` 根据旧基准中的生成源文件和当前源树创建两套 Cargo 包。包名保持一致以匹配原生加载器，构建特性区分不同构建脚本的输出。可用 `--previous` 加入事件合并前的生成宿主源文件作为额外候选。仅使用可信的本地生成代码。示例从仓库根目录执行，按本地安装设置 Skia 的离线归档、干净的基线 Ruvis 检出路径和独立 Cargo 目录。

~~~powershell
python -B tools/performance/template_wall/stage_joint.py --input target/wall-before --ruvis ../frozen/Ruvis --lock ../frozen/host/Cargo.lock --out target/wall-stage
cargo build --release --locked --offline -j1 --manifest-path target/wall-stage/pre/Cargo.toml
cargo build --release --locked --offline -j1 --manifest-path target/wall-stage/joint/Cargo.toml
python -B tools/performance/template_wall/joint.py --input target/wall-before --before target/old.exe --frontend target/p03.exe --backend "$env:CARGO_TARGET_DIR/release/rv-pre.exe" --joint "$env:CARGO_TARGET_DIR/release/rv-joint.exe" --out target/wall-joint --samples 10 --sustained 120
~~~

若编译了额外候选，给 `joint.py` 增加 `--previous` 和对应的程序路径。校验会拒绝旧版意外走入局部规划或新版意外回退的对照。默认按基准中的全部案例复核画面，在 `wall-40` 计时。用 `--case` 更换计时案例。用 `--verify-only` 只运行校验。运行 `check_invalidation.py --skia` 时，给它的 `--bin-dir` 提供同协议的 rv-wall-compile 和带 wall-skia 特性的 rv-wall-host。

候选强制全量对照同时设置 `RUVUE_FORCE_FULL_SYNC=1`、`WALL_NO_LAYOUT_OPT=1` 和 `WALL_FULL_PAINT=1`。每帧使用未保留的外部 XRGB 像素缓冲，严格比较同一绘制器的完整图像。旧绘制器沿用原始 RGB 和状态摘要。不同绘制器的渲染结果需单独统计差异。

`WALL_FRAMES` 指向已创建的诊断目录，每次 render 记录工作线程、准备前与准备后的累计提交项、区域、布局、绘制项和耗时。与 `WALL_AUDIT` 同时使用可保存中间像素，以区分按钮反馈和内容更新。截图会改变时序，因此稳定性统计只使用关闭这些选项的进程。每个版本单独预热，交错运行 4 个进程，保留所有有效样本、最近秩 P95、P99、最大值和超过 16,670 微秒的次数。

### 非绘制阶段和整表更新

给 `joint.py` 加上 `--render-timing` 后，持续运行的 Skia 宿主会开启 `WALL_RENDER_TIMING=1`。两侧宿主均需用当前探针编译。该模式单独启用后端绘制计时，保持逐帧跟踪和截图关闭。普通计时、像素验证与详细跟踪仍分别执行。

每个有效释放样本的 `nonpaint_us` 为该次总耗时减去这次所有绘制的累计耗时，包括事件投递、工作线程、属性提交、布局及其他等待。再按样本统计中位数、P95、P99、最大值和 `over_3000_us`。整帧超预算次数见 `over_16670_us`。各阶段分位数不可直接相减。缺少有效绘制计时的操作不会报告非绘制耗时。

固定树在挂载时为标量依赖预计算更新范围，保存纯视觉变体共用的圆角或字号、字重。事件样式只在同一轮刷新、固定树且无浮层副作用时复用交互采样。正常交互和视觉属性一起提交，仍由 Scene 验证完整批次。单格、静态文字、父子变体、悬浮和按下反馈都需与完整路径逐像素核对。

### 文字绑定与关系选择器

`check_invalidation.py` 同时核对纯文字更新与关系分组重叠的情况。当同一标量的每次读取都来自普通文字叶、叶子不参与关系判断且没有其他属性依赖时，可以只对这些叶子准备文字变更。若同帧交互、类名或其他输入已要求重算整组，则由组内的常规规划统一处理。动态结构、状态关系、无法确定影响范围的选择器和编辑中的样式保留原先的回退方式。

事件文档仍保留可查询的文字和类名。等字节宽度的文字原位写入，变长叶子按文档顺序记录替换，查询祖先时组合文本。重建文档时清除替换。挂载与稀疏更新也应分别观察，尤其要分开统计发送给窗口的空回调和实际绘制。
