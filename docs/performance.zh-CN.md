# M10-8 性能基准

[桌面窗口与 GPU 验收报告](m10-8c.zh-CN.md)

[English](performance.md) · [后端采用条件](m10.zh-CN.md)

## 运行

使用[基础样例](../tools/performance/App.ruvue)，组件库入口由 `COMPONENT_ENTRY` 指定。安装 Python 3.10 以上版本与 psutil，按[验收说明](m10-acceptance.zh-CN.md)配置 Ruvis 源码。先用 `tree --release` 预编译两套应用。保持构建、电源策略、缩放和后台负载一致，逐个运行。

```sh
cargo build --locked -p ruvue-cli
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

## 配对验收

[优化计划](m10-8b.zh-CN.md)

每次 Release tree 构建后单独保存其返回的可执行文件。两版保持相同的工况、主题、缩放、功能开关和引擎。BEFORE 和 AFTER 指向两份副本，CLI 指向当前命令行工具，COMPONENT_ENTRY 指向组件库入口。分别复测 V8 和基础工况，各自使用独立输出文件。配对测试交替启动，前后校验哈希，关闭计时插桩和主动阻塞探针。

```sh
python tools/performance/measure.py --baseline "$BEFORE" --candidate "$AFTER" --engine quickjs --workload fluent --runs 5 --out target/pair.json
python tools/performance/measure.py --candidate "$AFTER" --engine quickjs --workload fluent --trace --out target/profile.json
python tools/performance/measure.py --candidate "$AFTER" --engine quickjs --workload fluent --stall-probe --out target/stall.json
python tools/performance/check_sync.py "$AFTER" tools/performance/interaction.json
python tools/performance/fixture.py --entry "$COMPONENT_ENTRY" --rows 1000 --changed 10 --out target/scale/App.ruvue
python tools/performance/measure.py --cli "$CLI" --engine quickjs --entry target/scale/App.ruvue --rows 1000 --changed 10 --trace --out target/scale/trace.json
```

- 测量模式下，`RUVUE_TRACE=1` 启用逐步计数。一个动作内累计所有 flush 的桥接、同步和渲染时间。同步包含规划、样式选择、比较与构建。布局和绘制分别包含文字布局和文字绘制。工作线程排队、执行、传输和交付可能与 UI 阶段重叠，不能直接相加。工作线程计数排除首次挂载。重挂载耗时包含销毁和新建。
- 求值和复用按组件字段投影计数，包含列表外字段。载荷字节数统计内存条目与 UTF-8 内容，不计容器空余容量。工作线程镜像过滤未变化的盲写。发生变化的列表仍按完整值传输。保留版本检查及有序输入事件。
- 阻塞探针提交点击，最多等待两秒确认处理函数开始执行，再计时滚轮与绘制。要求绘制前后工作线程均在执行，原生产生重绘，最终几何正确且编辑可恢复。常规阻塞样本仍从事件入队前计时。
- 同步检查在同一程序中按主题和缩放分别运行强制规划与正常失效两条路径。每一步比较画面哈希、元素和事件记录。该检查独立于渲染器的完整重绘对照。
- 对 100、1,000 行分别修改 1、10、100 行。每次使用匹配的生成示例。交互预算仅适用于原始 100 行组件库全量修改工况。不支持峰值内存的系统返回空值。
