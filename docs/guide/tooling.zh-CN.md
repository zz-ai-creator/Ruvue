# CLI 与 AI 开发

[English](tooling.md) · [文档](../README.zh-CN.md)

使用与工程版本匹配的 CLI。先确定入口，在生成补丁前按需读取[机器可读参考](../reference/capabilities.json)。

```sh
ruvue capabilities --json
ruvue list --json
ruvue inspect select --json
ruvue context examples/rust-counter/Tags.rv --json
ruvue check examples/rust-counter/Tags.rv --json
ruvue test examples/languages/Rust.rv --scenario examples/languages/test.json --json
```

1. 用 `elements` 和 `elementContracts` 查询标签、属性、默认值和限制。原生模板指令查看 `rustView.directives`。
2. 编写样式前查 `cssLite` 与 `dynamicStyles`。文档工具额外生成 `cssProbes`。核对元素与取值，再以工程文件实际诊断为准。
3. 用 `context` 获取入口和组件契约，`check` 检查，`test` 执行操作。警告与错误分开记录。除文字外还要检查焦点和实际提交的值。

[CLI 手册](../cli.zh-CN.md) · [AI 工程规则](../../AGENTS.md) · [参考维护](../development/m30.zh-CN.md)
