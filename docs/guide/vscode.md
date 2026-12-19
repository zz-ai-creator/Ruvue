# Preview .rv in VS Code

[简体中文](vscode.zh-CN.md) · [Docs](../README.md)

1. In VS Code 1.90 or later, run **Extensions: Install from VSIX...** from the command palette. Select the supplied `ruvue-syntax-0.3.4.vsix` file. The extension is named Ruvue (`ruvue.ruvue-syntax`). This guide describes the local package. It does not assume a Marketplace release.
2. Open [Counter.rv](../../examples/rust-counter/Counter.rv). Choose Ruvue as the language mode if another extension handles `.rv`.
3. Click the editor title preview icon or run **Ruvue: Open Design Preview to the Side** (`ruvue.openPreview`).
4. Change `gap: 8px` to `gap: 24px`. After about 150 ms without typing, the panel updates without a save. Close the panel to stop.

The extension renders template structure and local CSS in a restricted HTML preview. It can read workspace-local `style src` files without a CLI or native build. Interpolation remains literal, loops show one item and branches can appear together. No project scripts or form actions run. Save and use [native watch](reload.md) to check state, focus, input and pixels.
