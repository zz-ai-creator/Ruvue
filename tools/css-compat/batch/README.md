# CSS 批量像素测试原型

在仓库根目录运行。纯规则的单元测试可以单独执行，不启动 Chrome、桌面宿主或其他专项。

~~~powershell
cargo test --locked -p ruvue-css
~~~

像素测试放在 CSS 测试工具里。它需要当前检出的 Ruvue 对应的 CLI、Rust、可用的 Chrome、Python 的 Pillow、Playwright 和 psutil。将 `RUVIS_PATH` 指向与本工作树匹配的 Ruvis 源码目录或其 crates/ruvis。可用 --browser 指定 Chrome 的路径。先按需构建一次 CLI。

~~~powershell
cargo build --locked --release -p ruvue-cli
python tools/css-compat/batch/test_batch.py
python tools/css-compat/batch/run.py target/release/ruvue.exe
~~~

日常命令批前调用一次 ruvue emit 生成 Rust 测试壳，用 Cargo 检查或构建一个测试程序。编译产物可复用。批内保留一个 Ruvue 进程和一个 Chrome 浏览器实例，串行处理用例。每次在独立测试目录写入 App.rv，调用当前后端生成 IR，重建文档、场景、焦点、模型及工作线程。离开用例前故意保留焦点和选中状态，检查工作线程唤醒端断开、文档引用释放。Chrome 在同一页里替换全部 HTML，仅用于这里无脚本、无外部资源的文档。普通保留状态的 watch 热更新不参与此测试。

每个用例记录初始、Tab 后空格切换、再次空格复位三帧。与 Chrome 的对照沿用 paint_triplet 原有三个 96 × 96 区域，RGB 零容差。对比在内存中完成，失败时保存实际图、预期图和差异图。常规预热单独处理第一个用例，不计入批内时长。

## 同一批次增加静态 Rust 对照

~~~powershell
python tools/css-compat/batch/run.py target/release/ruvue.exe --static
~~~

每个原始用例的 release 源码在批前生成，和 IR 测试壳一起编进一个 release 测试程序。每个静态场景只跑一次，与同一输入的 IR 三帧做整帧 RGB 对照。没有逐例 Cargo 调用。生成代码的总量仍随场景增加，静态内容变化也会触发重编。这个模式验证这些输入的可见结果，无法证明所有算法等价。

## 复用隔离性校准

~~~powershell
python tools/css-compat/batch/run.py target/release/ruvue.exe --out target/css-batch-validation --count 1000 --control
python tools/css-compat/batch/run.py target/release/ruvue.exe --out target/css-batch-validation --count 1000 --verify-control
~~~

第一条刻意逐例启动独立的 Ruvue 进程，记录三帧完整字节摘要。第二条复用同一对进程，按正序、逆序和固定种子的随机顺序逐例核对独立进程摘要、Chrome 区域像素和 Chrome 跨顺序整帧摘要。CLI、可执行文件、输入或计数变化，以及未完成的校准，都会使校准结果失效。两条命令均不属于日常运行。

默认输出到 target/css-batch，可用 --out 分开存放。report.json 记录预热外的批内时长、总耗时、测试壳链接次数、Chrome 版本、进程和资源采样。build.trace 与 execution.trace 分别记录准备阶段与批内通过 Rust 编译包装器观察到的编译单元。批内记录非空即失败。每个并发任务使用独立输出目录和独立可写 Cargo 目录，默认 Cargo 目录位于输出目录内。RUVUE_BATCH_TARGET 可指向本工作树专用的已有缓存。

当前仅接入 grid_keywords、grid_lines、grid_implicit、grid_named、flex_keywords、alignment 六个相同 Rust 布尔状态契约的测试。超过六个的输入只改变颜色来检查隔离和吞吐。其他脚本、布局断言、动画、外部资源、桌面输入和 GPU 路径仍由原验收负责。该原型不替换现有完整验收，也不给 ruvue-css 增加生产依赖。

## 原型实测

Windows，Ruvue 基线 add7451，Ruvis 141f46d，Chrome 159.0.8154.108，软件光栅化，DPI 比例 1。CLI 已就绪，日常测试使用本工作树已缓存的依赖。每行是一次本机测量，不设固定耗时门槛。

| 运行 | 测试壳链接次数 | 批内秒数 | 含准备及清理的秒数 |
| --- | ---: | ---: | ---: |
| 日常 6 例，新建壳 | 1 | 0.254 | 8.771 |
| 日常 6 例，复用构建 | 0 | 0.249 | 2.772 |
| 加静态对照 6 例，复用构建 | 0 | 0.255 | 2.701 |
| 1,000 份输入，三种顺序 | 0 | 126.112 | 128.818 |

首次准备含静态对照的 release 程序，Cargo 含依赖编译耗时 148 秒，测试壳链接一次。热运行的总耗时不能代表冷构建。批内编译单元记录均为空。原始六例三帧也与此前独立执行的 required 和 off 截图共 36 张整帧相符。

压力校准另耗时 45.17 秒，只启动独立 Ruvue 进程，不含浏览器，不能用它直接计算双端加速比。三轮期间原生句柄采样均为 83，原生进程私有内存从约 4.4 MiB 增至 9.2 MiB。Chrome 最后一次强制回收后为 1 个文档、19 个节点和 0 个 JS 监听器。这些数据仅反映本轮运行，长期内存稳定性仍需另测。
