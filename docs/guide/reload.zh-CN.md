# 热更新与恢复

[English](reload.md) · [文档](../README.zh-CN.md)

```sh
ruvue run examples/rust-counter/Tags.rv --watch
ruvue preview examples/languages/TypeScript.rv --engine quickjs --watch
```

一次运行一条命令。首帧可操作后修改文字或作用域样式并保存。宿主兼容时，会应用新的视图文档，无需 Rust 编译、链接或替换进程。保留组件身份和键可保留状态，移除实例或变更身份可能重置状态。

修改支持的脚本 setup 会重新挂载受影响实例。根脚本变化重置根状态。更新被拒绝时旧视图仍可操作，修正诊断后再次保存。外部 I/O 与共享 VM 全局写入无法回滚。修改 Rust、原生依赖、组件注册表或切换引擎需要显式重启。普通 Cargo 运行没有监听器。

[测量方法与延迟](platforms.zh-CN.md) · [原生视图边界](../native-views.zh-CN.md)

## 四次保存实验

| watch 下的修改 | 验证结果 |
|---|---|
| 计数后修改 scoped 颜色 | 兼容宿主保留计数和进程。 |
| 破坏模板闭合标签 | 查看诊断，上一版仍可交互。恢复闭合标签再保存。 |
| 改 TS 或 JS setup 的初始值 | 受影响实例重新挂载，检查新初值。兼容的混合宿主保留未受影响的 Rust 状态。 |
| 修改 Rust 方法或原生依赖 | 停止后重新运行命令构建。 |

可试用 [JS 录制器](../../examples/recorder-js/Recorder.rv)和 [TS 父级与 Rust 子级](../../apps/cli/tests/fixtures/rust/mixed/App.rv)。混合入口先查 `rustView.scriptAdapter` 和 `rustView.mixedWatch`，再选 QuickJS 或 V8。纯 Rust 事件直接调用原生动作，无需 JS VM。

## 先改界面，保留宿主

`ruvue new` 会生成一份供 AI 使用的 `AGENTS.md`。`ruvue init` 保留现有工程规则。可在[运费示例](../../examples/shipping/src/App.rv)目录打开两个终端。第一个终端运行 `ruvue run --watch`，等首帧就绪后，在第二个终端用 PowerShell 执行以下步骤。

```powershell
$before = ruvue check --ui --json | ConvertFrom-Json
if (!$before.ok) { throw "Invalid baseline" }
# Items -> Quantity, gap: 12px -> 16px
ruvue check --ui --expect-host $before.hostFingerprint --json
```

先按一次 Add item，再改界面。确认窗口仍显示数量 2 和 Delivery $0.00。文案变化后，测试场景中的可见名称也要按实际产品需求复核。还原后运行 `ruvue test`。

- `hostMatches: true` 表示生成的开发宿主源码、引擎和渲染器一致。`viewFingerprint` 标识视图文档。宿主变化时返回 `RV9017` 并以非零状态退出。保留原始基准，检查差异，再决定是否重启。
- 此检查不构建宿主。Cargo 工程可能查询元数据和编译器版本。`nativeChecked: false` 表示未做 Rust 类型检查。它不运行脚本，也不检查正在运行的窗口。外部依赖、原生源码和构建配置须另行核对。适用单个开发应用，排除原生扩展和共享纹理。
- 组件保留响应式数量、展示文本和事件入口。单价与免运费规则由 [rates](../../examples/shipping/rates/src/lib.rs) 负责。只读 getter 应保持纯函数。存储和网络操作由事件或任务调用服务。界面逻辑较长时可用 [外部 Rust 脚本](../../examples/rust-app/src/Counter.rv)。更改外部 Rust 脚本仍需编译。
- 改业务规则后执行 `cargo test -p rates`、`ruvue check` 和 `ruvue test`，再重启开发宿主。业务依赖内部的变化可能保持相同宿主指纹。
