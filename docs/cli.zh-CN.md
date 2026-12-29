# 命令行工作流

用 `ruvue api --json` 列出挂载 API，用 `ruvue api querySelector --json` 查询单项的 Rust、JS 和 TS 入口、支持范围和错误。无需项目。已知但未实现的浏览器接口会返回 `unsupported`，未知名称返回诊断。详见[脚本 API](script-api.zh-CN.md)。

新组件使用 `.rv`，兼容 `.vue` 与旧版 `.ruvue`。参阅[原生 Rust 视图、组件与热更新](native-views.zh-CN.md)，或运行 `ruvue run examples/rust-tasks/App.rv --watch`。

[English](cli.md) · 简体中文

[事件接口](reference/events.zh-CN.md) · [Rust 视图](native-views.zh-CN.md) · [宿主 API](guide/script-host.zh-CN.md)

`ruvue new desk` 默认创建不带脚本引擎的 Rust 计数器。使用 `ruvue new desk --lang ts` 或 `--lang js` 选择 QuickJS，追加 `--engine v8` 可选择 V8。用 `--git URL` 从 Git 获取 Ruvue 依赖，提交 Cargo.lock 锁定版本。直接用 Cargo 构建 Rust 示例时，首次运行 `cargo run` 前和每次修改源码后先执行 `ruvue prepare`。已有项目保留原脚本语言。

运行 `ruvue inspect project --json`，查看 `rustHosts` 中应用的 Cargo 直接依赖名和原生 Rust 预览宿主转发的依赖名。预览宿主通过项目声明的 Ruvue 名称或别名导出运行时。视图可以直接写 `ruvue::ruvue_runtime::tasks::WebSource`，无需额外添加运行时依赖。离屏渲染不提供桌面窗口接口。对照 `application.rendererManifests` 与 `preview.rendererManifest` 可以核实各自使用的 Ruvis 来源。预览快照校验失败时，`preview.rendererError` 会说明原因，渲染仍须通过校验。

Rust 监听函数应按 `api.rustAbi.handlerArguments` 的顺序接收参数。转发的点击事件传入 `PointerEvent`，即使 `api.emits` 对应的传输槽标记为字符串。记录参数按 ABI 顺序列出具名 `fields`。`inspect` 的 `styleSources` 列出自定义属性、变量引用、盒尺寸、弹性伸缩、间距及溢出声明的来源、字节偏移与选择器键。实际样式还取决于媒体条件、当前状态和继承。属性的 `default` 为空表示未声明静态默认值，Rust 代码仍可在运行时选择默认行为。

离屏场景成功时，原始宿主返回 `ok: true`、空的 `diagnostics`、`steps`、`events` 和 `version`。CLI 另行汇总构建诊断，并在 `executableDirectory` 中给出程序实际所在目录，供核对程序相对路径资源。验收还需检查进程退出状态。

使用 [Cargo 源码包](source-packages.zh-CN.md) 配置项目。使用 `ruvue ir FILE --json` 查看编译结果。

[交互与自动化测试协议](automation.zh-CN.md)

需要交叉检查 CSS 时，可单独构建 [Stylo 对照工具](../tools/css-reference/README.md)，再运行 `ruvue check FILE --fast --css-reference --json`。检查覆盖普通样式表和改写前的 scoped 样式块。常规检查和构建无需安装此工具。

### 常驻编译诊断

`ruvue check App.rv --emit-rust --json` 对单个应用执行完整检查，成功后使用同一份程序和常规 emit 生成器，在 `rust` 字段中返回桌面 Rust 源码。不能与 --fast、--ui、--mount、--scenario、--workspace 或 --strict 同用。

`ruvue context --batch --json` 和 `ruvue check --fast --batch --json` 从标准输入按行读取 UTF-8 JSON。前者给出上下文诊断，后者执行快速契约检查，保留 CSS 警告。每次请求沿用普通命令的项目查找和编译逻辑，响应只保留诊断。它们不会构建应用或执行完整的 Cargo 类型检查。

```json
{"id":0,"entry":"src/App.rv"}
{"id":1,"entry":"src/Other.rv"}
```

编号从 0 连续递增。每行响应包含 `schemaVersion`、`id`、`ok` 和 `diagnostics`。收到响应后可以改写同一路径。关闭标准输入后，核对末行 `{"schemaVersion":1,"completed":2}` 和进程退出码 0。两项都正确才能采纳这批结果。单项编译错误由该项 `ok:false` 表示，不会终止后续请求。格式错误、编号错误或固定渲染器校验失败会使整批失效。独立文件共享同一份渲染器配置，批次期间请保持依赖不变。项目仍各自解析配置。

`ruvue check --emit-rust --batch --json` 使用相同的请求格式、末行计数和退出码要求。完整检查可能调用 Cargo，请仅传入可信输入。按二进制读取标准输出。每项以一行 UTF-8 JSON 开始，包含 `schemaVersion`、`id`、`check`、`rustBytes` 和 `rustSha256`。`check` 保存完整检查结果，不含源码。继续读取恰好 `rustBytes` 字节，再读下一行。新源码与普通 `emit` 的 UTF-8 输出一致，包含末尾换行符 LF。用小写十六进制表示的 SHA-256 核对内容。若 `check.ok` 为真且字节数为零，从本批次已收到的源码中按摘要取回并再次校验。若 `check.ok` 为假，字节数为零，摘要为 null。

每项独立执行完整检查和代码生成。独立文件共用固定渲染器配置，仅对生成内容相同的输入复用源码组装结果。索引大小有上限，只保存摘要。Cargo 项目始终自行输出源码。需要区分各项的标准错误输出时，请并发读取或将其重定向至文件，每次收到响应后读至末尾再发下一项。

## Ruvis

用场景测试核对动态名称、隐藏、卸载、列表引用与样式。

```sh
ruvue test crates/ruvue-backend-ruvis/examples/Bindings.rv --engine quickjs --scenario crates/ruvue-backend-ruvis/examples/bindings.json --json
```

[Ruvue 语言与组件](language.zh-CN.md) · `ruvue capabilities --json` · `ruvue context FILE --json`

当前开发版使用仓库内 `vendor/ruvis` 的 Ruvis 快照。Windows 下需将生成的 `icudtl.dat` 与可执行文件一同交付到同一目录。CLI 在生成宿主前核对源码指纹。该快照尚无对应的公开发行包。 显式指定 Ruvis 路径时，CLI 依次读取 `--ruvis-path`、相对于清单的 `ruvis-path` 和 `RUVIS_PATH`。请使用与开发版指纹匹配的快照。首次运行可能需要网络。源码开发通过 `cargo build --locked -p ruvue-cli` 构建。

```sh
ruvue new Desk
cd Desk
ruvue check --json
ruvue build --release --json
ruvue run
ruvue preview --width 480 --height 280
ruvue render --output preview.png --scale 2 --json
ruvue tree --json
ruvue test --scenario smoke.json --json
```

当前快照支持 `skia-gpu`，但缺少逐帧硬件加速证明。请使用默认的 `software`。严格 GPU 请求会报错。

Rust 和无脚本界面直接运行原生代码。JS 和 TS 由工作线程执行。`run` 和 `preview` 都会打开交互窗口，加 `--smoke` 在首帧后退出。使用 `ruvue run --watch` 热更新 Rust 组件的模板与 CSS。

`tree`、`render` 和 `test` 无需打开窗口。用 `--motion reduce|no-preference|system` 指定运动偏好。`tree` 和 `render` 支持 `--advance-ms 750`，在采样前推进虚拟时钟，包含脚本定时器。默认值为零，上限为 3600000 毫秒。`--theme light` 和 `--theme dark` 注入外观并同步已有的 dark 开关。用 `{"clickAt":[150,200]}` 按窗口逻辑坐标点击。所有场景动作及参数示例见 capabilities 的 scenario.examples。通过 `{"assertStyle":{"label":"Progress bar","width":96}}` 验证逻辑宽度，或用 `background` 验证 RGB 面板颜色。步骤失败时返回非零退出码。在仓库根目录可执行 Recorder 场景。

```sh
ruvue test crates/ruvue-backend-ruvis/examples/Recorder.rv --engine v8 --scenario crates/ruvue-backend-ruvis/examples/recorder.json --json
```

## 项目与诊断

从入口或工作目录向上查找 Cargo.toml，读取 `[package.metadata.ruvue]`。无项目时可直接运行 App.rv 或 App.vue。使用 `ruvue metadata --json` 查看依赖、导出和资源。

使用 `ruvue inspect kit::Greeting --json` 按直接依赖键检查公开组件。返回来源、版本、属性、默认值、事件、模型、插槽与公开接口。名称唯一时可省略包名。未限定的内建名称始终查看内建元素。
