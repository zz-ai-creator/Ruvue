# CLI 与 AI 开发

[English](tooling.md) · [文档](../README.zh-CN.md)

使用与工程版本匹配的 CLI。先确定入口，在生成补丁前按需读取[机器可读参考](../reference/capabilities.json)。

```sh
ruvue capabilities --json
ruvue check examples/rust-counter/Tags.rv --strict --json
ruvue list --json
ruvue inspect select --json
ruvue context examples/rust-counter/Tags.rv --json
ruvue check examples/rust-counter/Tags.rv --json
ruvue test examples/languages/Rust.rv --scenario examples/languages/test.json --json
```

使用 `check --strict --json` 可在出现布局警告 RV9101 或外部 CSS 警告 RV9102 时返回非零退出码。诊断保留原有警告级别和源码位置。字节偏移从零开始，行号和 Unicode 字符列号从一开始。CSS 解析恢复报告汇总数量及首个问题位置。严格检查无法证明每个选择器都已命中或视觉正确，还需实际挂载和场景测试。

1. 用 `elements` 和 `elementContracts` 查询标签、属性、默认值和限制。原生模板指令查看 `rustView.directives`。
2. 编写样式前查 `cssLite` 与 `dynamicStyles`。文档工具额外生成 `cssProbes`。核对元素与取值，再以工程文件实际诊断为准。
3. 用 `context` 获取入口和组件契约，`check` 检查，`test` 执行操作。警告与错误分开记录。除文字外还要检查焦点和实际提交的值。

[CLI 手册](../cli.zh-CN.md) · [AI 工程规则](../../AGENTS.md) · [参考维护](../development/m30.zh-CN.md)

## 按引擎选择契约

下面查询仓库快照。顶层 `directives` 列出六项。Rust 组件读取 `rustView.directives` 中的全部十项，包括条件分支、文本和插槽。混合边界查 `rustView.scriptAdapter`。把 Rust 示例迁移到 TS 或 JS 时用所选引擎验证。

```sh
python tools/doc_query.py native input --property display
python tools/doc_query.py quickjs button
python tools/doc_query.py v8 select
```

核对必需属性、模型类型、属性列表中的事件、默认值和限制。CSS 样本为空表示该组合未测。告警可能伴随声明跳过。场景中验证计算样式和几何，再独立对比绘制像素。保留库源码和失败记录。参阅[标签](../reference/elements.zh-CN.md)、[CSS 探针](../reference/css.zh-CN.md)与[库对照](../compatibility/libraries.zh-CN.md)。
