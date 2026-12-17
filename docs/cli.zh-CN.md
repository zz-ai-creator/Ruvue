# 命令行工作流

[English](cli.md) · 简体中文

Ruvis 是唯一后端。清单仅需指定 `{"entry":"App.ruvue"}`。使用 `ruvue ir FILE --json` 查看编译结果。

[交互与自动化测试协议](automation.zh-CN.md)

## Ruvis

用场景测试核对动态名称、隐藏、卸载、列表引用与样式。

```sh
ruvue test crates/ruvue-backend-ruvis/examples/Bindings.ruvue --engine quickjs --scenario crates/ruvue-backend-ruvis/examples/bindings.json --json
```

[Ruvue 语言与组件](language.zh-CN.md) · `ruvue capabilities --json` · `ruvue context FILE --json`

需要提供 `desktop::run_with_frame` 的 Ruvis 开发版源码。依次从 `--ruvis-path`、相对清单目录的 `ruvisPath`、`RUVIS_PATH` 查找，最后尝试与 Ruvue 同级的 `Ruvis` 仓库。执行 `cargo build --locked -p ruvue-cli` 后，将生成的 CLI 所在目录加入 PATH。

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

无脚本界面直接运行原生代码。脚本由工作线程上的 QuickJS 执行，可用 `--engine v8` 或 `runtime.engine` 选择 V8。`run` 和 `preview` 都会打开交互窗口，加 `--smoke` 在首帧后退出。修改源码后需重新启动预览。

`tree`、`render` 和 `test` 无需打开窗口。`--theme light` 和 `--theme dark` 注入外观并同步已有的 dark 开关。用 `{"clickAt":[150,200]}` 按窗口逻辑坐标点击。所有场景动作及参数示例见 capabilities 的 scenario.examples。通过 `{"assertStyle":{"label":"Progress bar","width":96}}` 验证逻辑宽度，或用 `background` 验证 RGB 面板颜色。步骤失败时返回非零退出码。在仓库根目录可执行 Recorder 场景。

```sh
ruvue test crates/ruvue-backend-ruvis/examples/Recorder.ruvue --engine v8 --scenario crates/ruvue-backend-ruvis/examples/recorder.json --json
```

## 项目与诊断

从当前目录向上查找最近的 `ruvue.json`，缺省入口依次为 `App.ruvue` 和 `App.vue`。用相对路径直接导入组件。显式指定后端时只接受 `ruvis`，目标只接受 `rust`。脚本引擎与后端独立。检查 JSON 中的 `ok`、`diagnostics` 和命令退出码。
