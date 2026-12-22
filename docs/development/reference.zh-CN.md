# 维护参考手册

[English](reference.md) · [文档](../README.zh-CN.md)

使用同一份源码构建的 CLI。[生成脚本](../../tools/docs.py)读取 CLI 元数据，输出机器能力清单、双语参考页和文档索引。生成内容有误时修改契约来源或生成脚本。Rust 与 TypeScript 示例须和仓库中的应用保持一致。

~~~sh
cargo build --locked -p ruvue-cli
python tools/docs.py target/debug/ruvue
~~~

Windows 下使用 .exe 后缀。[文档 CI](../../.github/workflows/documentation.yml)检查生成结果、示例和链接。

## 内容所有权

| 读者的问题 | 维护入口 | 核对依据 |
|---|---|---|
| 如何实现一个交互 | [应用指南](../guide/workflow.zh-CN.md) | 可运行的 `.rv` 和场景 |
| 接口、语法和时序 | [Web API](../script-api.zh-CN.md)、[语言](../language.zh-CN.md)、[Rust 组件](../native-views.zh-CN.md) | 同版本 CLI、类型声明与行为测试 |
| 元素、事件和样式支持哪些值 | [元素](../reference/elements.zh-CN.md)、[事件](../reference/events.zh-CN.md)、[CSS](../reference/css.zh-CN.md) | 从能力清单生成，修改源契约后重新生成 |
| 谁实现、谁验收 | [架构所有权](../architecture/ownership.zh-CN.md)、[验证指南](../verification.zh-CN.md) | 模块边界和 CI 工作流 |
| 与浏览器有何差异 | [兼容性](../compatibility/libraries.zh-CN.md) | 保留同一批次的数据、环境及原图 |

[文档索引](../archive.zh-CN.md)列出全部页面。新增或改名时更新双语索引。使用指南链接到契约，避免重复维护成员列表。历史审计中的开放状态只对记录的版本有效。静态检查由 [doc_pages.py](../../tools/doc_pages.py) 执行，生成内容由 CLI 配合 `tools/docs.py target/debug/ruvue --check` 核对。
