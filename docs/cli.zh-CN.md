# M3 命令行工作流

[English](cli.md) · 简体中文

使用 `ruvue ir FILE --json` 查看类型化组件、绑定、样式与来源。`--backend slint` 优先于 ruvue.json 顶层 backend。当前只支持 Slint。详见 [M8](m8.zh-CN.md)。

按 [M7 执行模型](m7.zh-CN.md) 静态编译 UI。用户脚本统一由工作线程上的 QuickJS 或 V8 执行。脚本默认使用 QuickJS，可通过 `--engine v8` 或 `runtime.engine` 切换。没有可执行脚本时生成纯原生应用。

先查询项目，再按需检查组件签名，构建前检查入口。以下命令假设工作区二进制文件已加入 PATH。在仓库根目录运行 `cargo build --locked --bin ruvue` 生成工具。

```sh
ruvue new Desk
cd Desk
ruvue context --json
ruvue inspect Button --json
ruvue check --json
ruvue test --scenario smoke.json --json
ruvue render --output preview.png --json
ruvue tree --json
ruvue build --release --json
```

## 实施与验收

| 阶段 | 命令或能力 | 验收条件 |
| --- | --- | --- |
| M3-1 | 默认 .ruvue，兼容 .vue | 两种后缀可混合导入，生成相同 Slint，不加载 Vue 运行时。 |
| M3-2 | context、capabilities | 查询可达文件、注册名称、约束、常用命令和语法边界。静态编译契约 [1.0](static-v1.zh-CN.md) 已冻结。 |
| M3-3 | list、inspect、themes | 从当前注册表和导入图读取属性、必填输入、输出、事件、插槽及支持的主题令牌。 |
| M3-4 | check --json | 输出原始路径、行列、严重性、错误码、消息、修复建议与完整诊断。 |
| M3-5 | render | 无窗口软件渲染 PNG。 |
| M3-6 | tree | 查询生成的层次结构与原生元素数组，包括逻辑坐标、透明度、可访问性和可用测试属性。 |
| M3-7 | test | 运行 JSON 场景，首个失败步骤返回非零退出码。 |
| M3-8 | build、render、tree、test | 复用未变化的生成文件和 Cargo 构建产物。修改子组件会触发重新构建。 |
| M3-9 | new DIR | 创建双组件项目，包含入口、配置、忽略文件和测试场景。拒绝覆盖已有目录。 |

## 项目发现

从当前目录向上查找最近的 ruvue.json。最小配置为 `{"entry":"App.ruvue"}`。可选 libraries 对象将命名空间映射到 Slint 文件或目录。配置路径相对配置文件解析。无配置时按顺序查找当前目录的 App.ruvue、App.vue。命令行显式文件优先。inspect 使用 --entry FILE 指定入口。只遍历入口可达的导入，别名属于各自的导入模块。

临时加载组件库可用 --lib Kit=path/to/index.slint。inspect 显示 Slint 原始接口。bindable 表示标量回调能否绑定。部分方法及属性类型仍需原生 Slint。Button 的 @click 对应原始 clicked 回调。

## 自动化

JSON 使用 schemaVersion 1、ok 和命令专有字段，请同时检查退出码。RV0001 表示命令或宿主错误。RV1000 是通用源码错误，RV1001 是未知组件，RV1002 是属性缺失或不可写，RV1003 是未解析名称，RV1004 是类型不匹配，RV1005 是 CSS 错误，RV2000 是 Slint 诊断。前端在第一个错误停止。rendered 保留源码片段和导入链。项目有误时 context 可能只返回部分信息，后端语义检查请使用 check。

预览命令支持逻辑像素 --width 和 --height、最高 8 倍的 --scale 以及 --theme light、dark、system。显式尺寸仅在预览时替换固定根窗口尺寸。默认输出 preview.png，物理像素总数上限为 3200 万。tree 分别返回生成结构和运行中的元素。运行时可能包含内部控件和重复实例，字体也可能影响几何信息。

在仓库根目录运行 `ruvue test examples/recorder/Recorder.ruvue --scenario examples/recorder/smoke.json --json`，执行 [Recorder 的 13 步场景](../examples/recorder/smoke.json)。每步仅一个动作。click、assertVisible、assertHidden 精确匹配可访问名称。可见性检查使用几何范围与透明度，未分析像素遮挡。key 支持 Tab、Enter、Escape、Space、ArrowUp、ArrowDown 或单个字符。advanceMs 推进模拟时钟。screenshot 相对当前目录写入 PNG。

首次预览通过锁定的依赖编译独立 Rust 宿主。RUVUE_CACHE_DIR 可修改默认 target/ruvue 缓存位置，RUVUE_OUTPUT_DIR 可指定生成宿主目录。并行构建同名入口时应分别指定输出目录。cached 表示 Cargo 复用了可执行文件。每次仍会解析和检查源码。[CLI 测试](../apps/cli/tests/cli.rs) 覆盖混合后缀、嵌套诊断和缓存失效。运行 `cargo test --locked -p ruvue-cli --test cli -- --include-ignored --test-threads=1` 可包含原生预览验证。

可选 [V8 适配器](m4.zh-CN.md#可选-v8-适配器)使用独立工作区，通过 `--engine v8` 启用。
