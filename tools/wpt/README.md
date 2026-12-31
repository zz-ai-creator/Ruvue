# Rust Web API 验收

这些用例核对原生桌面行为，不计入浏览器的上游 WPT 通过数。事件、取消、矩阵和资源释放直接使用 Rust 测试。浏览器只生成独立的像素参照。

~~~sh
cargo test --locked -p ruvue-runtime --test event_target --test web_geometry --test resource_teardown
python tools/wpt/css-reftest.py target/debug/ruvue.exe --browser <Chrome路径>
python tools/wpt/performance.py target/debug/ruvue.exe
~~~

CSS 对照检查四组布局和颜色。Canvas 连续四帧检查局部更新、负尺寸、变换、清除及恢复，逐像素比较 RGB。

性能验收需要支持离线帧采集的调试 CLI。五次 Surface 测量分别预热三帧、记录三十帧，校验转换前的分配地址。三个新进程各运行九轮 Canvas 测量，每轮验证三组像素往返和 128 次单条绘制与一次批量绘制的结果。计时取第 3–8 轮中位数，进程峰值内存由三个子项目共用。命令缓冲区的地址和顺序由运行时单元测试验证。

添加 `--extended` 检查增量编译和场景脏区复制上限。原始结果和趋势保存在 `target/wpt`，只比较相同环境和输入的历史记录。
