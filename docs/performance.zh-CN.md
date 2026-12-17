# M10-8 性能基准

[English](performance.md) · [后端采用条件](m10.zh-CN.md)

## 运行

使用[基础样例](../tools/performance/App.ruvue)，组件库入口由 `COMPONENT_ENTRY` 指定。安装 Python 3.10 以上版本与 psutil，按[验收说明](m10-acceptance.zh-CN.md)配置 Ruvis 源码。先用 `tree --release` 预编译两套应用。保持构建、电源策略、缩放和后台负载一致，逐个运行。

```sh
cargo build --locked -p ruvue-cli --no-default-features
for engine in quickjs v8; do
  python tools/performance/measure.py --cli target/debug/ruvue --engine "$engine" --out "target/base-$engine.json"
  python tools/performance/measure.py --cli target/debug/ruvue --engine "$engine" --entry "$COMPONENT_ENTRY" --out "target/library-$engine.json"
done
```

CLI 生成优化后的软件预览程序。每轮启动独立进程。构建命令也会运行预览，因此系统文件缓存可能已预热。单独记录程序哈希、体积、缓存状态和检查、构建及生成元素树的总耗时。`launchMs` 包含创建进程和接收首帧通知，`readyMs` 从初始化计到软件首帧。重新挂载包括销毁前一个视图。

## 工况与断言

窗口为 800 × 600，缩放为 1×。Search 输入框高 32 px，列表视口高 568 px，包含 100 个键稳定的 32 px 按钮。每轮重新挂载 3 次，空闲 1 秒，滚动 166 步（向下 2632 px 再返回），逐字追加 100 次，交替替换全部标签 100 次。末行触发 100 ms 脚本循环。提交该操作后立即发送原生滚轮输入，在等待工作线程同步前先绘制。验证末行 y 从 568 变为 576、标签切换、恢复编辑和完整输入值。操作未生效或没有重绘时报告失败。独立滚动读数从派发开始计算，无法确定工作线程开始执行的准确时刻。

保留单次耗时、物理像素重绘面积、各阶段工作集及可用的私有内存。CPU 包括自动化开销，单逻辑核满载为 100%。短阶段可能低于系统采样分辨率。至少运行三个进程，分别计算中位数与最近秩 P95。以每次交互 16.67 ms 为 60 Hz 排查线。超时计数和实际掉帧分别记录。启动、重新挂载及主动阻塞不参与该预算。

## 比较边界

纯 Rust 使用 Ruvis 的 `baseline` Release 示例，整批更新直接修改绘制内容，主线程休眠模拟阻塞。组件库提供 Fluent UI React 生产模式页面，浏览器数据包括驱动往返和动画回调。三种路径分别报告。预览编辑和批量更新包括场景派发、同步等待和软件渲染。桌面输入到呈现延迟、GPU 重绘、实际帧间隔和冷磁盘启动需另行测量后才能决定默认后端。
