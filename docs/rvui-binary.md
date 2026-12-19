# RVUI Binary v1 验收

Rust 视图使用 `ruvue build --release --dynamic-view` 后，同名 .rvui 与 exe 配套分发。普通 `prepare` 同样生成二进制文档。静态 Release 无需该文件。升级旧 JSON 包时请同时重建宿主与文档。调试时用 `ruvue emit --release --dynamic-view --json` 查看 view 字段。开发热更新保留逐行 JSON 协议。

## 文件与加载

20 字节小端头依次存储 RVUI、版本 u16、保留位 u16（零）、总长度 u32、绑定计划绝对偏移 u32、正文 CRC32。CRC 用于检测损坏。正文是 MessagePack 位置记录，独立的可选 Plan 段保留字段名以兼容省略的可选字段。位置字段顺序变更需要升级版本。文档上限 128 MiB，解码深度上限 128。编译器从开发 IR 生成文档，宿主直接解码类型化视图、样式与计划，检查表引用和宿主契约。旧 JSON、错误版本、截断、尾随数据与校验失败均应拒绝。

## Windows 测量

i7-11800H，rustc 1.100.1，Ruvis 0.2.1。RV-Explorer M1 共 20 节点。大型样本由 [生成脚本](../tools/rvui-fixture.py) 创建，1,000 行包含绑定文本和按钮，共 4,002 节点。各组使用 native 图形 Release，默认优化。每组预热 1 次，再轮换顺序启动 16 次。表中为中位数 / P90。[逐次记录](rvui-binary.csv) 的第 0 轮仅预热。

old 是 0ac2c8f 的 JSON 通用值树，binary 是 v1 发布宿主。dual 与 paired 使用字节相同的实验宿主，分别直接解码类型化 JSON 与二进制，用于分离格式与移除通用树的影响。实验宿主仅用于此次对照。

加载从 main 到 rvui_decode，含读取、解析和校验。首帧从进程启动到提交，窗口可见时间另列于 CSV。峰值工作集由 GetProcessMemoryInfo 在窗口可见至少 120 ms 且取得首帧记录后采集，含窗口及渲染资源，无法单独归因给解码器。

|组别|RVUI 字节|exe + RVUI MiB|加载 ms|峰值工作集 MiB|首帧 ms|Plan 解码 ms|
|---|---:|---:|---:|---:|---:|---:|
|old-m1|93610|10.43|2.683 / 3.542|26.504 / 26.551|82.301 / 94.458|—|
|binary-m1|19574|11.92|0.655 / 0.764|26.129 / 26.195|70.930 / 84.189|0.064 / 0.076|
|dual-m1|93610|12.98|1.113 / 1.913|26.160 / 26.242|74.179 / 81.507|—|
|paired-m1|19574|12.91|0.664 / 0.897|26.180 / 26.223|75.311 / 93.082|—|
|old-large|6316966|16.36|138.622 / 180.007|111.398 / 111.562|331.182 / 448.878|—|
|binary-large|664528|12.53|15.655 / 18.914|78.211 / 78.414|183.465 / 220.028|0.918 / 1.082|
|dual-large|6316966|18.91|56.285 / 89.729|78.557 / 78.758|235.110 / 324.765|—|
|paired-large|664528|13.52|16.549 / 24.634|78.240 / 78.398|195.358 / 251.490|—|

## 结论

RVUI 分别缩小 79.1% 和 89.5%。动态宿主 exe 增大约 1.56 MiB，导致 M1 整包增加 1.49 MiB，大型样本整包减少 3.83 MiB。同一实验宿主切换格式后，大型样本加载中位数由 56.285 降至 16.549 ms，峰值工作集仅减少约 0.32 MiB。与旧路径相比，内存改善主要出现在去除通用 JSON 树的步骤。启动时间还受宿主、系统调度与渲染影响。

本轮暂缓绑定字节码。两个样本的完整 Plan 段分别占 1,408 和 143,988 字节，解码中位数约占加载时间的 9.8% 和 5.9%。即便完全省去该段解码，大型样本的典型收益也只有约 0.92 ms。该段还包含槽位、绑定位置与事件表。本次数据没有覆盖高频状态更新的表达式执行成本。若此后交互性能分析发现绑定求值成为瓶颈，再单独对比字节码。

## 复测

1. 用 `python tools/rvui-fixture.py target/large` 在新目录生成大型样本。M1 使用 RV-Explorer 项目的 Cargo.toml。
2. 分别使用 0ac2c8f 与本版 CLI，在 M1 目录执行 `ruvue build --engine native --release --dynamic-view --json`，大型样本在命令中增加入口路径 `target/large/App.rv`。将返回的 executable 和 view 复制到同一目录，按组名重命名，保持文件主名一致。两版应各自使用匹配的 Ruvue 依赖。
3. 在 Windows 执行 `python tools/bench-startup.py old-m1.exe binary-m1.exe old-large.exe binary-large.exe --output results.json` 可复测发布路径。脚本按标题 RV Explorer 和 PID 定位窗口。dual 与 paired 为开发中间版本，未随发布路径保留。

## 回归

- CLI 动态发布通过 M1、rust-tasks 和 Rust / QuickJS 混合组件场景。Cargo 普通 prepare 后以 `cargo build --release --features dynamic-view --locked` 构建，smoke 通过。
- M1 五个宿主（四个性能组及 Cargo）在 Tab 和 Enter 操作前、操作后各自逐像素一致。两个样本的 JSON 调试导出 view 字段与基线相等。
- 真实窗口热更新事务及 Cargo 开发检查通过。首次并发运行时保存延迟超过预算，独立复测 3 次保存 P50 312 ms，最大 350 ms。
