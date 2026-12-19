# M26 工作台读屏验证

## 验证范围

验证 Windows 上实际屏幕阅读器的输出。与[UI Automation](rust-first-acceptance.zh-CN.md)共享同一组工作台，分别记录纯 Rust、TS 和 JS 在 QuickJS、V8 的实测表现。UIA 的名称、值和焦点检查独立于读屏结论。此工具不会切换讲述人、采集桌面音频、读取其他窗口或替操作者判定播报是否正确。

在已配置好读屏软件的独立测试桌面上使用 Python 3.12 和 PowerShell 7。先运行工作台自动检查，已有同版本构建目录可直接复用。以下命令中的 `$cli` 指向本轮命令行程序，`$out` 为新目录，`$renderer` 指向指定 Ruvis 检出。保留配套构建文件、CLI 和提交版本。

```powershell
python tools/check-workbench-uia.py $cli $out --ruvis-path $renderer
$sheet = Join-Path $out "listening.json"
python tools/workbench-reader.py $out $sheet --prepare
```

## 实测

同一份记录只使用同一套读屏软件与设置。先填写 `reader`、`version`、`language`、`settings`，注明 Windows 版本、浏览或焦点模式、详细度、键入回声等影响结果的选项。每次从新进程开始，使用被测工作台自身的焦点顺序。命令只应运行本地可信构建目录下的工作台程序。

```powershell
$name = "rust-native"
$build = Get-Content -Raw (Join-Path $out "$name/build.json") | ConvertFrom-Json
& $build.executable
```

依次验证 `rust-native`、`ts-quickjs`、`js-quickjs`、`ts-v8` 和 `js-v8`。保持其它窗口关闭或不在测试桌面上。按以下顺序逐步聆听，允许使用读屏软件的当前焦点或当前值查询命令，注明哪些结果需要主动查询。保留漏读、多读、错误播报和焦点逃逸。读屏软件截获快捷键时记录模式和实际结果。没有执行的步骤保留未测。

| 步骤 | 操作与核对点 |
| --- | --- |
| name | Tab 到 Name，确认名称与编辑角色。输入 Ada |
| rejected | Tab 到 Rejected，按 End 并键入两次 x，检查两次拒绝后实际值仍为 Ada，区分按键回声与控件值 |
| locked | Tab 到 Read only，核对名称、值和只读状态 |
| review | Tab 跳过 Disabled，焦点至 Review 按钮 |
| outer | Enter 进入 Review tasks，初焦 Confirm，核对对话框名称及按钮 |
| wrap | Shift+Tab 到 Back，再 Tab 返回 Confirm，范围保留在外层 |
| inner | Enter 进入 Confirm review，焦点至 Done，Tab 后仍在内层 |
| return | 第一次 Escape 返回 Confirm，第二次 Escape 返回 Review |

在 `observations` 中填写 `heard` 的实际听写或“无播报”并说明偏差。`status` 取 `passed`、`fail`、`partial` 或 `untested`。有部分反馈时使用 `partial`，在 `heard` 中保留听测原话，并在 `pending` 中写明待核对内容。部分反馈仍阻止验收通过。遇到失败仍保留记录，改变语音、语言或版本后另建表。实际听写中只记录本工作台的测试数据。

```powershell
python tools/workbench-reader.py $out $sheet
```

检查器比对 5 份可执行文件和 5 份视图的 SHA-256、步骤、记录完整性及提交者判定。出现未测或失败时退出非零。即使退出成功，仍需人工确认听写内容符合实际语义。不能用模拟文字、UIA 属性或预期用语填充 `heard`。

## 当前结果

本轮 `589b38f` 运行时配合 Ruvis `d0f28da`，自动化 155 条记录通过。已实际生成空表，审计返回 40 项未测并退出非零。删除步骤、空听写标通过、替换程序指纹、替换视图指纹、无效状态和覆盖旧表六种反例均被拒绝。尚无听写数据。

## 对话框归属与实际播报

复用上述五份工作台，外部 UIA 客户端沿 ControlViewWalker 从焦点按钮和标题文字分别向上查找最近的 Window，按 UIA 元素身份与命名模态窗口比较。五种配置各 31 条既有记录通过。新增 dialogPaths 共 15 组，依次为 Review tasks 内的 Confirm、Confirm review 内的 Done、返回 Review tasks 内的 Confirm。该路径使用 InvokePattern 打开与关闭，未模拟 Esc 或 Tab。

纯 Rust 中文 Windows 讲述人默认设置的人工反馈已确认输入回声、按钮角色和按钮名称，另反馈只读不可写、禁用不可选。对话框标题是否播报及拒绝输入后的实际读值尚未确认。UIA 归属检查不作为语音证据。

## M26 中文 Windows 讲述人复测

[逐项听测记录和产物哈希](m26-reader-results.json)覆盖纯 Rust、TypeScript 和 JavaScript 各自配 QuickJS 或 V8 共五种配置。讲述人 10.0.19041.4522，中文默认设置。每组 8 项，共 40 项通过，未测、部分和失败均为 0。听测者先报告纯 Rust 输入回声与按钮名称，再分组确认具体播报。其余四组由听测者逐组确认与纯 Rust 一致。记录为听测摘要，未录音。早期反馈中的待确认内容由后续复听补齐。

测试由 UIA 定位起点，随后按键间隔约 5 秒。首次纯 Rust 输入重放因前台保护未发键，恢复前台后完成。JavaScript + QuickJS 首次按名称定位到非编辑节点，改为按 Edit 角色定位。该组和 TypeScript + V8 在 Done 处丢失前台，停止按键，重新聚焦 Done 后继续 Tab 和两次 Escape，听测者确认两段。两组均不计作无中断连续运行。其余配置未发现该中断。仅覆盖本次工作台、语音环境和操作序列。

可用 `python tools/workbench-reader.py <原工作台构建目录> docs/m26-reader-results.json` 核对五份程序及视图指纹与记录完整性。该命令不重现语音。
