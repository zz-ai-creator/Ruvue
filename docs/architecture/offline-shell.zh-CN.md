# 离线宿主验证

[SH0–SH1 审计](sh0-sh1-audit.zh-CN.md) · [SH2–SH9 准入条件](sh2-sh9-plan.zh-CN.md)

## 范围

保留现有独立进程门禁。试点只在软件渲染的开发预览宿主中复用可执行文件，批次协议只供仓库内部验证。没有新增应用 API、RVUI 版本或 Ruvis 依赖。测试代码使用受信任的本地文件。这里的 Sandbox 代表一代应用资源，不能隔离任意 Rust 静态变量、用户线程、文件系统或原生扩展。此类用例继续使用独立进程。

- SH2–SH3 由 CLI 对最终装配源码、清单和构建配置计算摘要。批次固定执行文件、引擎和能力。宿主一次只安装一份文档，模板绑定从文档借用，脚本、类型表、图像路径及越过线程的回调名称归持有者所有。切换前要求最后一份强引用可回收。桌面保态更新仍使用原有静态绑定预算。
- SH4–SH5 每帧独立运行 Preview，使用相同的步骤、布局、渲染和事件投递。关闭时停止新 Web 请求，已认领的请求返回真实结果。工作线程在 VM 存活时清理组件。等待任务、原生端口、图像线程、图形目录和宿主释放。收到关闭回执后才能处理下一帧。超时、无效输入、脚本错误或清理失败均终止进程。标准输出专供协议，诊断写标准错误。
- SH6 桌面 watch 保留修订握手和待处理输入。UI 在试投影和等待提交或恢复时不能同步响应普通 Web 请求，该窗口内同步请求立即报告断开，非阻塞释放仍可排队。未能清理或恢复时关闭工作线程。保态更新不承诺撤销外部 I/O。
- SH7 纯 Rust 不创建 VM。脚本测试默认 V8，每代创建新引擎，QuickJS 单独运行。混合宿主按现有规则惰性创建脚本会话。产品引擎默认值不变。

## 复验

在干净工作树选择与验收相同的 RUVIS_PATH，配置 RUVUE_DEV_ROOT 及独立的构建和宿主缓存目录。Python 需要 psutil。Windows 的 V8 构建目录与 Cargo 注册表放在同一驱动器。使用 debug CLI 获取内部测试输入。脚本需要从仓库根运行。

```powershell
cargo build --locked -p ruvue-cli
$cli = Join-Path $env:CARGO_TARGET_DIR debug/ruvue.exe
node tools/offline-bridge.cjs
python tools/offline-shell.py $cli
python tools/offline-shell.py $cli --group script
python tools/offline-shell.py $cli --group mixed
python tools/offline-shell.py $cli --group script --engine quickjs
python tools/offline-shell.py $cli --group mixed --engine quickjs
pwsh -File tools/verify.ps1 -Level L3
```

SH8 在 target/offline 下记录每组的输入包、逐代轨迹和报告。准备阶段通过标准 CLI 运行场景并收集 IR；复验另取独立进程结果作逐步骤对照。计时使用同一批次入口，对照组每帧新进程。测量包括测试驱动、序列化、进程启停和轨迹写入。三轮压力和三个计时对照分开。计时轮不做系统进程枚举。计时只反映已编译宿主的重放，不能外推到编译或完整 L3。

门槛为正序、逆序、固定种子乱序各至少 1000 次，每 100 次记录线程、句柄、私有内存和常驻集。Windows 试点保留每次采样的线程 ID。系统空闲线程会自行退出，线程增长按相对首样本新增的活跃 ID 数与相对历史最小值的增量取大值，上限为 2。句柄、私有内存和常驻集的极差上限分别为 8、32 MiB、48 MiB。它们用于筛查，仍需人工复核趋势。每代要求同一 PID、顺序递增、无旧活动资源、VM 创建销毁相等、结果与独立进程一致。动态大输入与中断失败另行核对。measured 表示采样成功，smoke 仅供开发，均不能替代 SH9 放行决定。原有事件对象身份差异、独立静态发布、Chrome 专项以及真实 GPU、系统 IME 等继续单列。
