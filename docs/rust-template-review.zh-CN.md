# Ruvue 原生 Rust 组件模板复评

[写法与限制](native-views.zh-CN.md) · [M21 复审记录](m21-review.zh-CN.md) · [架构与里程碑](rust-first.zh-CN.md)

## 结论

T1～T4 在同目录 Rust 组件上通过。开发者可以在已有 Rust 接口内调整页面结构、样式、条件、列表、表单和组件组合。首次构建完成后，保持相同入口、Rust 模块、依赖与构建配置，修改模板和 CSS 只需更新视图文档。编译器仍会解析模板、检查类型和计算样式。实测没有 Rust 编译单元执行，也没有重新链接应用。

本轮停在 M22 之前。评估从原生框架的使用场景出发，直接在 Rust 父子组件和原生宿主上验收。每个原生场景都要求 `requiresVm: false`。Vue 对照用于检查写法兼容性，已有 TS/JS 路径单独回归。

## T1～T4 结果

| 项目 | Rust 组件应能完成的任务 | 复验结果 |
| --- | --- | --- |
| T1 组件根节点 | 保持子组件封装，父层控制显示、布局、原生属性及监听器 | 父子 `v-show` 同时生效，隐藏后保留计数。类与样式合并，原生名称、尺寸、禁用和点击可更新。声明的 Props、Models、Emit 优先，冲突的原生监听器报错。 |
| T2 数据绑定 | 从 Rust 数据生成分组选择、动态类与嵌套列表 | 字符串类、对象、数组和条件可以组合。单选值支持字符串和整数，检查模型类型。同一组共享键盘导航，外层重排后同值选项仍按组隔离。 |
| T3 诊断与发现 | 人和代码助手可以确定可写范围，修正非法模板 | `ruvue capabilities --json` 的 `rustView` 公布原生子集、限制及重编译条件。测试覆盖错误作用域、类型、重复绑定、未知属性、根监听器冲突和不支持的语法。 |
| T4 构建边界 | 常见界面编辑快速反馈，脚本改动按 Cargo 单元重建 | CLI 28 次视图检查及单独 Cargo 工程的模板、外部 CSS 两次编辑，均为零 Rust 编译、零链接。修改 Rust 函数体、重命名动作时，CLI 每次只重编并链接应用单元。 |

## 实际覆盖

Windows x64，Ruvis `9556ea4`。下面五组均走 `--engine native`，分别运行浅色、深色和 1×、2× 四种组合，共 20 次、588 步，全部通过且无诊断。

| 场景 | 每组步数 | 主要覆盖 |
| --- | ---: | --- |
| [任务列表](../examples/rust-tasks/App.rv) | 21 | Rust 子组件、输入模型、默认和具名插槽、添加、重排、删除 |
| [列表行](../apps/cli/tests/fixtures/rust/row/App.rv) | 10 | 行内字符串、复选框写回与键控更新 |
| [嵌套循环](../apps/cli/tests/fixtures/rust/nested/App.rv) | 42 | 多层键、别名、范围、分组模板、条件、插槽及子组件状态 |
| [组合表单](../apps/cli/tests/fixtures/rust/complex/App.rv) | 26 | 受控文本、开关、多行文本、单选、多个子实例与事件 |
| [根属性及单选组](../apps/cli/tests/fixtures/rust/bindings/App.rv) | 48 | 显隐、根节点属性、类和样式、动态单选值、方向键、禁用与重排 |

两个真实 Windows 窗口分别验证根应用和重复子组件。每个窗口在编辑前后的句柄不变。第一组确认 CSS 改变按钮位置，错误字段和除零均保留上一版，恢复后可继续操作。第二组确认隐藏的子项退出无障碍树，恢复后仍有原计数。新增和移除嵌套循环后，原顺序、计数及父组件事件仍正确。修改子脚本会提示重启。UI Automation 的验证范围是控件树和交互，未测读屏播报。

工作区常规测试通过 142 项，另行执行的 32 项宿主测试全部通过。格式、严格 Clippy 和 `git diff --check` 通过。四种主题和倍率组合已写入 [native_task_scenarios](../apps/cli/tests/rust_views.rs)，随宿主测试运行并检查行为语言、引擎、步骤数、诊断和 VM 标记。

## 如何判断没有重编译

跟踪脚本通过 `RUSTC_WRAPPER` 记录实际编译单元和链接请求，单列工具链查询。分别预热计数器、组件组合和根绑定三个原生宿主。对可执行文件核对 SHA-256 和修改时间，同时检查场景结果。首次构建、修改 Rust 及故意制造的 Rust 编译错误单独计量。

| 路径 | 检查次数 | 观测 |
| --- | ---: | --- |
| CLI 计数器 | 10 | 文案、层级、外部 CSS、getter、动作、表达式、未知字段、未知动作、无效 CSS、恢复 |
| CLI 组件组合 | 3 | 子模板和样式、新增嵌套循环、增加已导入组件的使用位置 |
| CLI 根绑定 | 9 | 显隐、属性、样式、单选表达式、类数组、行内和作用域 CSS、新增候选类、事件写法 |
| CLI 检查和出图 | 6 | 原色、换色、恢复各执行一次 `check` 和 `render`。宿主哈希前缀始终为 `bf2a9d7738`，PNG 依次为 `6b97e5dfef`、`7b15f19b02`、`6b97e5dfef`。 |
| 独立 Cargo 工程 | 2 | 每次先 `ruvue prepare` 再 `cargo build --locked`。生成的 Rust 源码与二进制哈希、修改时间不变。视图哈希前缀从 `4c116a1d42` 变为 `93096576a0`，单独改 CSS 后变为 `426d7985b2`。 |

哈希仅标识本轮记录。脚本按每轮前后关系断言，允许不同路径、工具链和机器产生不同哈希。独立 Cargo 首次构建记录 161 个编译单元，最后仅改 Rust 函数体时只有 `rust_counter` 重编并链接，视图内容不变。该结果不保证任意应用只重编一个文件或一个函数。

## 还有哪些限制

1. **数据与行为**。模板可读取现有字段、只读 getter、向量和列表行，使用类型化表达式及具名动作。新增字段、动作、Rust 依赖或组件导入会改变编译输入。独立 Cargo 使用上次准备的文档，编辑后需要先执行 `ruvue prepare`。
2. **组件抽象**。目前可组合同目录 Rust 组件及静态组件，单根透传限支持的原生属性和事件。标量 Props、Models 和显式 Emit 已验证。集合型 Props、通用模型更新观察与拒绝回写、模板引用、作用域插槽、布局事件载荷仍需独立设计和测试。跨包 Rust 组件及混合脚本组件未纳入本轮。
3. **表达式与样式**。保留可型检、无副作用的模板表达式。复杂运算放在 Rust。暂缺可选链、空值合并、任意方法调用、动态组件、动态指令参数、通用事件及模型修饰符。字符串类只从作用域内适用样式中选择，单节点最多 8 个局部类条件。原生渲染没有 HTML 注入目标。
4. **热更新**。保留窗口和仍存在的 Rust 实例，原生控件会重建。焦点、文本选区、滚动位置和已卸载组件状态不保证保留。开发宿主每次会话最多 256 次更新或累计输入 128 MiB。本轮没有评估大型界面延迟分位数、长期内存或跨平台表现。

对当前目标，优先保持 Rust 行为接口和视图文档的分离。下一轮若要扩大模板范围，应先给出可复现的纯 Rust 使用场景、预期行为、错误用例及视图编辑零重编检查。现阶段无需引入 JS 执行环境来解释模板。

## 复跑

先配置 [Ruvis 路径](cli.zh-CN.md)。以下命令在仓库根目录执行，Windows 示例使用默认 Cargo 目标目录。

```powershell
cargo build --locked -p ruvue-cli
$cli = "target/debug/ruvue.exe"
& $cli capabilities --json
& $cli test apps/cli/tests/fixtures/rust/bindings/App.rv --scenario apps/cli/tests/fixtures/rust/bindings/test.json --engine native --json
python tools/check-rust-view.py $cli --cargo
powershell -NoProfile -File tools/check-rust-watch.ps1 -Binary $cli
powershell -NoProfile -File tools/check-rust-watch.ps1 -Binary $cli -Components
cargo fmt --all --check
cargo test --workspace --locked
cargo test -p ruvue-cli --locked -- --ignored --test-threads=1
cargo clippy --workspace --all-targets --locked -- -D warnings
```

各场景使用同目录 `test.json`，可追加 `--theme light` 或 `--theme dark` 和 `--scale 1` 或 `--scale 2`。可选的 `node tools/check-vue-templates.cjs <Vue 安装目录>` 在 Vue 3.5.22 下检查了 11 份模板及嵌套顺序与事件参数。运行 Rust 组件不依赖这项对照。
