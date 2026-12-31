# Rust 模块和组件导出

[English](modules.md) · [源码包](source-packages.zh-CN.md) · [Cargo 应用](cargo-apps.zh-CN.md)

组件共享有两个入口。用 Cargo 的普通 Rust 模块和可见性共享函数与数据类型。用包清单中的 `package.metadata.ruvue.components` 公开模板可引用的组件。

## 跨包示例

[基础包](../examples/source-packages/base/Cargo.toml)导出 Caption，组件库在 [Greeting.rv](../examples/source-packages/kit/src/Greeting.rv) 中导入它。应用通过直接依赖的别名 `kit` 导入 Greeting，同时调用 Rust 函数处理数据。只有 kit 能直接访问 base 的组件。应用需要单独声明 base 依赖才能直接导入 Caption。

组件库的构建脚本调用 `ruvue_build::export()`。Cargo 用唯一的 `links` 名称向直接依赖者传递元数据。应用调用 `ruvue_build::compile_rust()`，在二进制入口使用 `ruvue::app!()`。详见[应用入口](../examples/source-packages/reader/src/App.rv)。

在仓库根目录运行 `python tools/cargo-native.py` 可检查跨包更新、资源重命名、未导出组件和间接依赖访问。
