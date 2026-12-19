# 在 VS Code 预览 .rv

[English](vscode.md) · [文档](../README.zh-CN.md)

1. 使用 VS Code 1.90 或更高版本。在命令面板执行 **Extensions: Install from VSIX...**（从 VSIX 安装），选择已取得的 `ruvue-syntax-0.3.4.vsix`。扩展名为 Ruvue（`ruvue.ruvue-syntax`）。此处按本地安装包说明，未确认市场发布。
2. 打开 [Counter.rv](../../examples/rust-counter/Counter.rv)。如果其他扩展接管了 `.rv`，在语言模式中选择 Ruvue。
3. 点击编辑器标题栏的预览图标，或执行 **Ruvue: Open Design Preview to the Side**（`ruvue.openPreview`）。
4. 把 `gap: 8px` 改成 `gap: 24px`。停止输入约 150 毫秒后，右侧预览会刷新，无需保存。关闭面板即可停止。

插件使用受限 HTML 预览展示模板结构和样式，支持工作区内的本地 `style src`，无需 CLI 或原生构建。插值保留原文，循环展示一项，条件分支可能同时出现。预览不执行工程脚本或表单操作。验证状态、焦点、输入和实际像素请保存后使用[原生热更新](reload.zh-CN.md)。
