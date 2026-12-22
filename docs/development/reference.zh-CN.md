# 维护参考手册

[English](reference.md) · [文档](../README.zh-CN.md)

使用同一份源码构建的 CLI。[生成脚本](../../tools/docs.py)读取 CLI 元数据，输出机器能力清单、双语参考页和文档索引。生成内容有误时修改契约来源或生成脚本。Rust 与 TypeScript 示例须和仓库中的应用保持一致。

~~~sh
cargo build --locked -p ruvue-cli
python tools/docs.py target/debug/ruvue
~~~

Windows 下使用 .exe 后缀。[文档 CI](../../.github/workflows/documentation.yml)检查生成结果、示例和链接。
