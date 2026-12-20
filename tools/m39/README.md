# Consumer diagnostics

Run `python tools/m39/consumer.py target/debug/ruvue.exe ../Ruvis` from the workspace. The script creates a temporary Rust application and removes inherited RUVIS_PATH. Use a renderer checkout offering the complex-scripts feature. It checks both the default registry renderer and the supplied checkout.

* `ruvue check --ui --json` inspects the project without starting a host. A missing host report means it has not been measured.
* `ruvue check --fast --strict --json` rejects the unsupported external border-bottom declaration with RV9102 at byte 6. Use the supported border properties when they express the same design.
* `ruvue check --mount --json` evaluates initial bindings. An empty dynamic accessible name must fail at mount.
* `ruvue check --scenario scenario.json --json` also exercises the action. Use `--expect-host` to reject an incompatible host identity before testing.
* `--complex-scripts` requires renderer support and a separate host build. Verify available and enabled independently in the toolchain report.

## 新消费者验收

在仓库根目录运行 `python tools/m39/consumer.py target/debug/ruvue.exe ../Ruvis`。本地 Ruvis 需提供 complex-scripts。脚本在临时项目中分别检查注册表版本与指定源码。静态检查可获取能力表，动态空名称需要挂载才能判定。严格模式应在外部样式第 6 字节报告 RV9102。版本冲突应返回 RV9017。场景检查还会执行点击，分别核实可选功能是否可用、是否开启及宿主缓存是否隔离。
