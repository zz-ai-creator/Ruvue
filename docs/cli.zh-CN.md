# 命令行工作流

新组件使用 `.rv`，兼容 `.vue` 与旧版 `.ruvue`。参阅[原生 Rust 视图、组件与热更新](native-views.zh-CN.md)，或运行 `ruvue run examples/rust-tasks/App.rv --watch`。

[English](cli.md) · 简体中文

[M20 行为接口](m20.zh-CN.md) · [M21 Rust 脚本和 Vue 模板](m21.zh-CN.md) · [架构复审](m21-review.zh-CN.md)

`ruvue new desk` 默认创建不带脚本引擎的 Rust 计数器。使用 `ruvue new desk --lang ts` 或 `--lang js` 选择 QuickJS，追加 `--engine v8` 可选择 V8。用 `--git URL` 从 Git 获取 Ruvue 依赖，提交 Cargo.lock 锁定版本。直接用 Cargo 构建 Rust 示例时，首次运行 `cargo run` 前和每次修改源码后先执行 `ruvue prepare`。已有项目保留原脚本语言。

使用 [Cargo 源码包](m11.zh-CN.md) 配置项目。使用 `ruvue ir FILE --json` 查看编译结果。

[交互与自动化测试协议](automation.zh-CN.md)

## Ruvis

用场景测试核对动态名称、隐藏、卸载、列表引用与样式。

```sh
ruvue test crates/ruvue-backend-ruvis/examples/Bindings.rv --engine quickjs --scenario crates/ruvue-backend-ruvis/examples/bindings.json --json
```

[Ruvue 语言与组件](language.zh-CN.md) · `ruvue capabilities --json` · `ruvue context FILE --json`

需要提供 `desktop::run_with_frame` 的 Ruvis 开发版源码。依次从 `--ruvis-path`、相对清单目录的 `ruvis-path`、`RUVIS_PATH` 查找，再尝试与 Ruvue 同级的 `Ruvis` 仓库。若同级目录不存在，CLI 在自己的工作区按当前宿主平台运行 `cargo metadata --locked`，使用解析出的 `ruvis` 源码。首次获取依赖可能需要联网。显式路径有误或同级仓库损坏仍会报错。执行 `cargo build --locked -p ruvue-cli` 后，将生成的 CLI 所在目录加入 PATH。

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

桌面命令 `build` 和 `run` 默认使用 `--renderer software`。Windows 上可用 `ruvue run --renderer gles --release --smoke` 请求 ANGLE D3D11 硬件渲染。将 `RUVUE_ANGLE_DIR` 指向可信目录，其中需包含相同构建、匹配架构的 `libEGL.dll` 和 `libGLESv2.dll`，也可以自行将两者放到 `build --json` 返回的可执行文件旁。分发时保留适用的 ANGLE 及第三方声明。构建结果中的 `requestedRenderer` 记录请求值。GLES 应用会逐帧检查，回退到软件渲染时会报错退出。用 `--renderer software` 可重新构建无需 ANGLE 的版本。

Rust 和无脚本界面直接运行原生代码。JS 和 TS 由工作线程执行。`run` 和 `preview` 都会打开交互窗口，加 `--smoke` 在首帧后退出。使用 `ruvue run --watch` 热更新 Rust 组件的模板与 CSS。

`tree`、`render` 和 `test` 无需打开窗口。用 `--motion reduce|no-preference|system` 指定运动偏好。`tree` 和 `render` 支持 `--advance-ms 750`，在采样前推进虚拟时钟，包含脚本定时器。默认值为零，上限为 3600000 毫秒。`--theme light` 和 `--theme dark` 注入外观并同步已有的 dark 开关。用 `{"clickAt":[150,200]}` 按窗口逻辑坐标点击。所有场景动作及参数示例见 capabilities 的 scenario.examples。通过 `{"assertStyle":{"label":"Progress bar","width":96}}` 验证逻辑宽度，或用 `background` 验证 RGB 面板颜色。步骤失败时返回非零退出码。在仓库根目录可执行 Recorder 场景。

```sh
ruvue test crates/ruvue-backend-ruvis/examples/Recorder.rv --engine v8 --scenario crates/ruvue-backend-ruvis/examples/recorder.json --json
```

## 项目与诊断

从入口或工作目录向上查找 Cargo.toml，读取 `[package.metadata.ruvue]`。无项目时可直接运行 App.rv 或 App.vue。使用 `ruvue metadata --json` 查看依赖、导出和资源。

使用 `ruvue inspect kit::Greeting --json` 按直接依赖键检查公开组件。返回来源、版本、属性、默认值、事件、模型、插槽与公开接口。名称唯一时可省略包名。未限定的内建名称始终查看内建元素。
