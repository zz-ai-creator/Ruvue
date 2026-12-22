# 热更新与恢复

[English](reload.md) · [文档](../README.zh-CN.md)

## 长期架构原则

1. **优先实现可交互的界面。** 新功能先用现有状态和动作完成最小可用界面。更新和修复先检查模板、绑定与 CSS，尽量让首帧之后的迭代保持零 Rust 编译、零链接、零宿主重启。确实缺少原生能力时，补齐接口并验证构建。
2. **`.rv` 脚本尽量只负责响应式逻辑。** 保留状态、展示计算和事件入口。判断一条规则离开界面后是否仍然成立。例如金额如何展示属于视图，订单能否免运费属于业务模块。把持久化、网络访问和权限判断交给可独立测试的服务。

开发和评审都应说明实际验证的交互及必要的重编译原因。仅凭指纹相同无法证明编译次数。

```sh
ruvue run examples/rust-counter/Tags.rv --watch
ruvue preview examples/languages/TypeScript.rv --engine quickjs --watch
```

一次运行一条命令。首帧可操作后修改文字或作用域样式并保存。

## 保存后会发生什么

| 改动 | 兼容的开发宿主如何处理 |
|---|---|
| CSS | 首次载入完整视图。结构、绑定和资源引用等价且样式变化可表示时提交画刷差量。共享槽位重排、结构变化或宿主拒绝差量时回退到完整视图。 |
| 模板 | 更新视图。保留稳定身份和键有助于保留状态，移除实例或更换键可能重置状态。 |
| JS / TS | 可重载的 setup 改动会重新挂载受影响实例。根脚本变化会重置根状态。 |
| Rust、Cargo 依赖、宿主注册表或引擎 | 显式重启，Cargo 按需编译和链接。使用 `ruvue::prepared!()` 时先重新执行 `ruvue prepare`。 |

更新被拒绝时先修复诊断再保存。旧视图可继续使用，但外部 I/O 与共享 VM 全局写入无法回滚。普通 Cargo 运行没有监听器。设置 `RUVUE_WATCH_AUDIT=1` 可观察 `snapshot` 和 `bytes`，分别表示是否构造完整候选及传输字节数。完整视图回退与重新编译 Rust 是两个独立过程。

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
