# Slint 组件注册

[English](component-registry.md) · 简体中文

默认加载 Slint 内建元素和标准控件。编译器直接读取组件的公开属性、回调、枚举、继承关系和子元素插入点，按需生成导入。

项目可通过 ruvue.json 的 libraries 字段或 --lib 指定入口文件。目录只读取当前层的 .slint 文件。建议显式指定命名空间，避免重名。

```sh
cargo run --locked --bin ruvue -- inspect Kit.Panel --lib Kit=examples/registry/vendor/index.slint
cargo run --locked --bin ruvue -- run examples/registry/RegistryDemo.ruvue --lib Kit=examples/registry/vendor/index.slint
```
