# Rust 组件迁移与回退

## 迁移前

记录入口、CLI 版本、源代码提交、应用和组件库的 Cargo 清单与锁文件，保存通过回归的整套发布目录及 SHA-256 清单。在独立目录用相同数据和场景运行旧版本，固定主题、倍率、渲染器与脚本引擎。外部写入使用录制结果，禁止两份应用同时写同一项目。

运行 `ruvue context App.rv --engine quickjs --json`，核对 `behavior`、`requiresVm` 和 `vmSources`。最后一项定位参与脚本执行的模块或引入链。逐个迁移叶组件，按展示、按钮、编辑与模型、上下文和列表、计时器、弹层、复杂编辑器推进。混合期显式选择 `quickjs` 或 `v8`，保留两种引擎的测试。纯 Rust 入口执行 `ruvue context App.rv --engine native --json` 时应看到 `requiresVm=false` 和空来源。另对实际宿主检查依赖树和链接结果。

## 验证与诊断

保留绑定名称和模板，将 `const state = ref(0)` 和 `function add() { state.value += 1 }` 移到 `<script lang="rust">` 内的标准 Rust 声明。

```rust
type State = i32;
fn add(n: &mut State) { *n += 1; }
```

用 `ruvue check App.rv --fast --json` 检查模板契约，再去掉 `--fast` 进行 Cargo 类型检查。冷检查有独立元数据，先预热再测编辑。`ruvue test App.rv --engine native --scenario steps.json --json` 返回的 `hostCache` 提供键、模式、引擎、渲染器、构建配置、Cargo 新鲜度与变化原因。命中缓存仍要核验实际渲染变化。用 `tools/check-rust-view.py CLI --cargo` 记录 rustc 单元和最终链接。

## 回退

- 旧脚本应用恢复原始入口和依赖，重启根实例。开发命令设置 `RUVUE_DEV_HOST=off` 切回专用编译宿主，检查 `execution=compiled`。恢复 `auto` 后，支持共享宿主的脚本样例应显示 `shared`。该开关不将 Rust 组件转换成脚本。
- 原生应用停止旧进程后，从上一个通过验证的发布目录恢复程序、同名 `.rvui`、资源、必要的动态库及配套锁文件，核对每个文件哈希再启动。保留故障包以便复查。禁止将新视图单独覆盖到旧程序，契约相同也可能存在行为差异。
- 每次切换引擎都启动新进程，检查初态、事件及截图。参考 `python tools/check-rust-migration.py CLI 新输出目录`。演练使用无外部副作用的计数器和独立宿主缓存，保留每次进程结果、源文件摘要和各版构件摘要。涉及项目数据版本变化时另行验证备份和数据恢复。

## M26 实测范围

Windows 本地调试构建，浅深主题与 1×、2×。两种脚本分别通过 QuickJS、V8 共享宿主运行，迁入原生后恢复脚本原始字节，再分别运行专用宿主与共享宿主。含原生升级和恢复共 64 次场景，5 个独立宿主键，每次从 0 开始。相同主题、倍率及预期计数的步骤与 PNG 一致。该样例没有对外发射的业务事件。

桌面程序分别启动第一版、第二版和从第一版副本恢复的程序。将第二版改过动作名的视图与第一版程序错配时，进程拒绝加载并报告行为契约冲突。故意引入未定义的 Rust 名称时构建失败。恢复前逐文件比较第一版摘要，包含生成宿主的 Cargo.lock。此项未模拟安装器、业务数据降级或跨平台迁移。

## 单独验证无 VM

在安装好两个引擎构建依赖的机器上运行 `python tools/check-rust-no-vm.py CLI 新输出目录`。默认新建宿主缓存，可用 `--cache 路径` 重用 Cargo 下载及编译产物。工具创建独立 App.rv，分别生成测试和桌面宿主，保存 Cargo 特性树、普通依赖树、详细构建日志、实际静态链接参数和生成文件。用 `cargo rustc --locked -- --print link-args` 重新链接，运行这次链接出的程序。审计要求链接输入包含 ruvue-runtime 和 Ruvis，排除 QuickJS 和 V8。生成清单中的 `script` 也用于 Rust 行为，不能仅根据特性名判断引擎依赖。

`RUVUE_VM_AUDIT=1` 让 NativeView 在挂载和卸载时向标准错误输出当前共享脚本会话数，每次进入引擎工厂之前另记一行 `ruvue-vm create`。它只覆盖原生视图路径，不统计外部 crate 私自加载的运行时。工具同时验证含 TS 子组件的入口被 native 拒绝，使用 QuickJS、V8 分别打开该窗口时各创建一次会话。

Windows 调试版实测，原生测试宿主完成点击和计数变化，桌面宿主完成启动退出。两者挂载与卸载时均为 0，全程未进入引擎工厂。两个混合宿主均记录一次创建，挂载和卸载前均为 1。运行 `cargo test --locked -p ruvue-runtime --no-default-features` 共 32 项通过，普通依赖树没有 Ruvis 或脚本引擎。

## 跨包修改成本

运行 `python tools/check-rust-edits.py CLI 新输出目录`。工具建立独立应用、公开组件包 edit-kit 及其依赖 edit-math。通过 rustc 包装器记录编译单元，在最终宿主链接时转发到当前 rustc 实选的链接器。结果保存在 results.json 及各阶段的命令输出中。下表为 Windows MSVC 调试构建单轮实测，单位 ms，已有共享依赖缓存，首次准备后逐项修改。

| 修改 | prepare | check | test | 其中最终链接 | 确认交互总耗时 | 重建范围 |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| CSS 字号 | 162 | 603 | 527 | 0 | 1294 | 无 |
| 模板文字 | 164 | 484 | 533 | 0 | 1183 | 无 |
| 无参 add 改绑为 jump(state) | 155 | 491 | 529 | 0 | 1178 | 无 |
| Rust 函数实现 | 163 | 843 | 1905 | 602 | 2916 | edit-kit、宿主 |
| 依赖包函数 | 164 | 858 | 1863 | 589 | 2887 | edit-math、edit-kit、宿主 |

总耗时从保存后开始，串行执行 prepare、check、test，直到独立测试宿主点击 Add 并确认更新后的文本和字号，包含进程启停与结果读取。最终链接耗时已计入宿主 rustc 和 test。这个值是离线交互确认的上界，不能代替实窗呈现耗时或热更新延迟。模板改绑使用已注册的另一个签名，没有新增 Rust 声明。三次视图编辑在检查和执行阶段均未启动编译单元或链接器。单轮数值不用于推算分位数。
