# Rust 原生多窗口运行时

## 入口与所有权

应用通过 `ruvue::electron` 管理 App 和 BrowserWindow，通过 `ruvue::web` 操作文档。宿主提供 html 与 body。模板允许空内容、文本、任意支持的元素、组件或多个相邻节点，无需窗口标签或指定根。启动尺寸和标题写在外层 template。作为组件导入时只挂载内容。新窗口使用同一编译入口，通过启动数据选择已编译内容，参见[双窗示例](../../examples/host-api/Windows.rv)。

每个窗口保留独立的 Worker、Document 和组件状态。窗口 ID 包含运行批次和序号，日志中的 w0 不能反查窗口。窗口句柄不延长窗口寿命。关闭后旧句柄无法再取得 App，即使同一应用仍有其他窗口。App 按运行批次持有共享服务，末窗释放注册表所有权，外部持有的 Arc 可独立存活。析构和用户回调在注册表锁外运行。

## 订阅与背压

`App::provide/shared` 共享具体类型。只有投影期间 Rust getter 读取的 Signal 建立订阅。每次求值按分支更新依赖，卸载清理，重投影失败时恢复原视图并重发失效。每视图按需使用一条通知路径，按实例和字段合并。慢窗口只需读最新值。batch 只合并本线程的通知，值即时可见，不保证多个值原子提交。

定向消息按窗口身份投递，仅限 opener 与其直接子窗双向通信，不绑定组件代次。消息和窗口事件共用 128 项队列，已有 127 项时拒绝新消息，为关闭请求预留位置。状态变更可合并。App 近期事件独立保留 128 项，两个队列均由单个消费者排空。不要用消息替代共享状态。

## 退出与能力边界

首个原生呈现后就绪。quit 按创建逆序请求关闭，任一有效关闭否决都会停止后续请求，已关闭窗口不恢复。过期序号无权否决重试。普通末窗产生 WindowAllClosed 后产生 Quit，主动退出跳过前者。destroy 绕过关闭守卫。未提供 before-quit、will-quit、独立事件循环或 Chromium。窗口命令返回受理结果，实际状态以观测为准。客户区使用 DIP，外框物理快照不能代替跨屏 DIP。混合 DPI、Screen 和完整窗口操作另行验证。

机器契约见 [rustView.windowRuntime、signals 和 template](../reference/capabilities.json)。[原生宿主指南](../guide/native-host.zh-CN.md)说明参数限制和错误处理。

## BrowserWindow 契约

显隐、焦点、最小化、最大化、恢复、全屏和交互缩放复用现有命令端口。注册表直接读取标量，避免为查询复制显示器列表。WindowEvent 的状态变化来自相邻系统观测，不根据命令推断。详细调用约束见[窗口指南](../guide/native-host.zh-CN.md)。切换全屏的桌面事件和文档 fullscreenchange 分别投递。几何仅承诺客户区 DIP，位置只在原生快照中提供物理坐标。外框几何、标题读回、主动失焦、运行时更换父级及平台窗口外观继续关闭。类型化窗口事件复用原生消费队列，不承诺 Electron EventEmitter 的同步回调时序。

## 验收与性能基准

在 Windows 交互桌面执行，使用同一生成宿主，两次启动分别采集趋势及核对行为。

~~~powershell
cargo build --locked -p ruvue-cli
$exe = (target/debug/ruvue.exe build examples/host-api/Windows.rv --engine native --json | ConvertFrom-Json).executable
./tools/host-windows.ps1 -Binary $exe -Benchmark
./tools/host-windows.ps1 -Binary $exe -Cycles 3
cargo test --locked -p ruvue-runtime
~~~

同进程逐步增加至 1、4、10 个窗口。stageMountMs 首段含进程启动，后两段分别新增 3、6 窗，含 UI Automation 的命名和查找。burstMs 每档五轮，每轮单次 batch 写入一万次，计时从触发按钮到逐窗读到预期值，含 UIA 和测试端 20 ms 重试等待。readbackMs 单测一次稳定读取。两者均不代表 GPU 呈现延迟。privateBytes、workingSet、peakWorkingSet 分别为应用进程私有字节、工作集和累计峰值。idleCpuMs 采样一秒，零读数不能证明零系统唤醒。

进程内验收另测一千次视图挂卸、跨运行过期 ID、并发写入、慢消费者合并、关闭背压及热更新回滚。它不等价于一千次系统窗口创建。早期 [AP 原型](../../tools/ap-probe/src/main.rs) 只测静态订阅表与命令，不与真实窗口数据直接比较。

### Windows 实测记录

同一份原生宿主，125% 缩放，独立复测时未并行运行本专项构建。时间单位 ms，内存单位 MiB。数据用于趋势对照，不能作为跨机器的硬阈值。

|窗口数|阶段挂载|万次写入到全窗可读，中位数|五轮范围|稳定读回|私有内存|工作集|峰值工作集|空闲 CPU|
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|1|667.6|149.0|142.1–188.9|7.3|7.15|34.39|35.50|31.25|
|4|997.7|545.7|487.7–590.7|8.5|14.23|41.42|42.52|0.00|
|10|1641.0|1306.9|1237.5–1374.1|21.2|28.93|55.68|56.78|15.62|

### 独立待办：共享状态批量写入

十窗耗时仍随订阅窗口数明显增长。批处理合并通知，写入过程仍逐次处理依赖。后续应分开测量写入、失效登记、窗口调度与呈现，避免仅靠端到端数据推断瓶颈。
