# M34.5–7 Rust-first 架构和性能复审

[计划](m34.zh-CN.md) · [上一阶段](m34-review.zh-CN.md) · [开发指南](guide/script-host.zh-CN.md) · [API 清单](reference/capabilities.json)

基于 Ruvue `a079ce5`，默认依赖 crates.io Ruvis 0.2.2。保留 Rust 类型化请求和 UI 线程独占资源的设计。脚本适合提交图形批次、修改关键帧和读取结果。高频绘制优先用保留图元和原生时钟。停止在 .7。

## 所有权和执行次序

1. Rust 动作从 Tasks 取得当前窗口 Host。JS 和 TS 在工作线程通过同一个 Action 枚举提交。Rust 不加载 JS VM。三条路径都不把 Scene、监听器、时钟或 Drawing 句柄带出 UI 线程。新增的数据回复使用 serde_json::Value，Rust 读回仍需检查字段。纯 Rust 的数据回复有分配成本。
2. 队列和单次消费回执分别最多 256 项。提交与执行时均校验挂载身份、隐藏、禁用和 IME 组合状态。执行阶段用名称和实例二次定位。过期操作被取消。请求到达 UI 线程后，批内的动画命令共用 CSS 时钟。nextFrame 在下一次 capture_host 完成，挂载消失返回取消。宿主快照、最近应用的运动值、GPU 提交和屏幕显示各有独立含义。
3. 脚本资源按挂载实例持有。快照仅从显式引用或 ID 的索引核对存活，不对整个场景再建一份集合。图形内层属于原生父节点，父节点移除时递归释放，脚本侧随后清理槽位。没有把旧相机或图元迁移到同名的新实例。原有 Rust :source 与组件 ref 路径保留。
4. 生成宿主发生变化，需要配套重建 CLI、宿主及运行时。本轮没有修改业务规则，也未改变普通模板和 CSS 的热更新策略。未独立计数热更新时的编译和链接次数。

## 分项复核

- **M34.5**。同一节点的同类回调由 Ruvis 替换。快捷键按组合键区分。每实例最近 128 条事件按序拉取，满时淘汰最旧项。不会在输入回调内同步进入 JS。支持逻辑和物理快捷键、拖动、接触、触摸识别、文本来源和接收。未实现系统级热键及文件拖放。手势和原始接触分别解绑。Ruvis 候选通过 Cargo 元数据 `listener-lifecycle = 1` 选择带代次的监听接口，CLI 生成宿主以注册请求票号索引原生令牌。替换、重挂和重复解绑不会移除新回调。默认注册表与普通 Cargo 生成路径不承诺单项解绑。旧版关闭 drop 仅拒绝文本，不能保证父级接管。
- **M34.6**。Canvas 每批提供完整录制指令，支持状态栈、变换、路径、裁剪和文字。Drawing 保留矩形、多边形、图元 ID 和相机。世界坐标 hit、投影与反投影、批尾 PNG 导出可读回。最多 4096 条命令、64 层 Canvas 保存、65536 字节文字或 65536 个多边形顶点，导出限制 512×512。独立内层双轴裁剪。尺寸或比例改变时重新同步。批次预检不保证底层失败回滚，多批可能重复同步。路径与位图提交分别上报。
- **M34.7**。每挂载一个脚本动画，层号 2³¹。播放替换当前脚本动画，更新保留时间线。每个属性独立抽取关键帧，端点必须齐全。支持透明度、双轴平移、弧度旋转、双轴缩放及逐段贝塞尔。支持延迟、次数、方向和填充。暂停、继续、取消恢复、冻结由 Ruvis 实现。减弱动态在提交时消除延迟和时长并限制一次，不自动重写已启动的轨道。暂未开放任意多个脚本层、跳转、速率控制和全部 CSS 属性。

## 可复现证据

从仓库根目录运行。Windows 默认 CLI 为 `target/debug/ruvue.exe`。监听专项的第二个参数是带新能力的 Ruvis 工作树。

```powershell
python tools/host-api.py target/debug/ruvue.exe
python tools/host-studio.py target/debug/ruvue.exe
python tools/host-listeners.py target/debug/ruvue.exe ../Ruvis
python tools/host-api-windows.py target/debug/ruvue.exe
python tools/host-api-windows.py target/debug/ruvue.exe --studio
cargo test -p ruvue-runtime --lib --release app::tools -- --include-ignored --nocapture --test-threads=1
```

- 原宿主矩阵 20 组 151 步。Windows 120 DPI 三宿主核对标题及 500×300 客户区。
- [Studio](../examples/host-api/Studio.rv) 和 [StudioScript](../examples/host-api/StudioScript.rv) 覆盖原生 Rust、TS/JS × QuickJS/V8。每组合两倍率各 18 步、减弱动态 13 步，共 245 步。纯 Rust requiresVm 为 false。50 张图检查两个色块的精确颜色、面积和横向位置。1× 蓝色 6000 像素，橙色 1152 像素，位移 0、10、10、20、0，2× 面积乘四、位移加倍。100ms 暂停后推进 300ms 保持中点。减弱动态直接得到末值。未宣称整图逐像素相等。
- [Resources](../examples/host-api/Resources.rv) 单进程连续 100 次重放、1600 步。200ms 动画中途替换，100ms 样本从原轨 20 变为新轨 6。移除并恢复相同键后，实例变化、图元数清零、拾取为空、缩放复位、旧动画不可采样。验证资源逻辑隔离，未测进程常驻内存上界。
- [Input](../examples/host-api/Input.rv) 在两语言两引擎共 32 步，验证触摸、平移、释放和文本投递。先核对 Ruvis 触摸识别早于原始移动和结束事件的顺序，再校正初稿断言。[Lifecycle](../examples/host-api/Lifecycle.rv) 两引擎本地各 46 步、注册表各 6 步。包含快捷键冲突、旧令牌解绑、长按取消、独立保留原始接触或手势、Leave、父接管、按下后卸载、拖动中解绑 Cancel。使用方向键验证解绑后按键，避免 CLI 将未消费的 Ctrl+字母解释为编辑器命令。采用合成输入，未验证实体触摸屏、IME 和跨应用拖放。

## 性能与风险

Windows x64，release，单测试线程。每档每进程预热 30 次，再取 300 次，三次独立进程分别统计 P50/P95 后取中位，单位微秒。使用一个已挂载引用，固定 FillRect 指令。Rust 路径计入请求克隆，JSON 路径从预编码字节反序列化，均含验证、入队、取出和释放。同期有其他回归任务。未计 VM 调用、UI 线程执行、GPU 和窗口合成。

|每批条数|Rust P50 / P95|JSON P50 / P95|
|---:|---:|---:|
|1|0.3 / 0.6|0.6 / 0.7|
|1000|22.4 / 29.5|114.4 / 159.3|
|4096|81.5 / 99.9|492.5 / 604.4|

大批量的主要可见开销是 JSON 解码。1000 条 Rust 的三次 P50 在 7.7–30.7 微秒间波动，不能据此推算帧率。优先复用 Drawing，只提交变化的图元。固定数组长度上限不能代替总字节预算，PNG 字节转 JSON 数组和未消费结果会放大内存。事件过载时会失去旧事件。大量挂载时按请求线性查找节点、每次刷新检查视口仍有成本。后续应单独测多节点、批量导出与真实帧时间，再决定是否增加反向索引、二进制回执及按帧合批。

## 回归记录

- `tools/verify.ps1 -Native -WebParity` 通过。工作区单独重跑 267 通过，47 项默认忽略。额外运行 23 项原生回归、原生图像基线、浏览器宽度和 CSS 对照、11 个公开示例 × 两个引擎。既有断言未放宽。严格 Clippy、格式检查通过。
- `tools/docs.py --check --smoke` 检查 193 篇文档和 30 组共 181 步。Rust 和 TS 的画布片段分别通过 CLI check，三个 TS 脚本与生成声明通过 TypeScript 5.9.3 strict。脚本 API 修订为 3。首次并行回归时，旧生成宿主遇到新增枚举分支 E0004。配套重建后完整重跑通过，保留旧失败记录。
- Windows 实窗在 120 DPI 下，以临时副本将图形命令回执显示在标题。`--studio` 用 UI Automation 依次激活 Play、Pause、Inspect，三宿主均收到 Playing、Paused 和 `1/1/12/137/true/20/0.5/none`，客户区 500×525。这里校验的是末值和回执，暂停中点由虚拟时钟校验。此前直接向窗口投递按键时，独立三宿主曾全部成功，随后联合运行曾在首个操作没有收到标题回执，后台模拟指针也未稳定。曾检测到未获得前台。保留此自动化差异，不认定为键盘稳定性通过，不以 UIA 替代原键盘断言。
