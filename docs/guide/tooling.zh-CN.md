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

[CLI 手册](../cli.zh-CN.md) · [AI 工程规则](../../AGENTS.md) · [参考维护](../development/reference.zh-CN.md)

## 按引擎选择契约

下面查询仓库快照。顶层 `directives` 列出六项。Rust 组件读取 `rustView.directives` 中的全部十项，包括条件分支、文本和插槽。混合边界查 `rustView.scriptAdapter`。把 Rust 示例迁移到 TS 或 JS 时用所选引擎验证。

```sh
python tools/doc_query.py native input --property display
python tools/doc_query.py quickjs button
python tools/doc_query.py v8 select
```

核对必需属性、模型类型、属性列表中的事件、默认值和限制。CSS 样本为空表示该组合未测。告警可能伴随声明跳过。场景中验证计算样式和几何，再独立对比绘制像素。保留库源码和失败记录。参阅[标签](../reference/elements.zh-CN.md)、[CSS 探针](../reference/css.zh-CN.md)与[库对照](../compatibility/libraries.zh-CN.md)。

## 检查实际挂载的视图

普通 `check` 检查契约，并在适用时进行原生代码类型检查。对于可信应用，可用同一入口离线挂载或回放场景。以下命令都会执行应用代码，不能证明实窗焦点或读屏播报正确。

~~~sh
ruvue check tools/m35/Viewport.rv --mount --engine native --json
ruvue check tools/m35/Viewport.rv --scenario tools/m35/viewport.json --engine native --json
~~~

动态无障碍名称即使类型正确，初始值也可能为空。先检查实际挂载，再用场景覆盖状态变化。可追加 `--strict` 将已报告的 CSS 和布局警告纳入失败条件。挂载检查只接受单个应用，不能同时使用工作区检查、`--fast` 或 `--ui`。

### 核对依赖依据

* `toolchain.cli` 表示 CLI 包版本。`applicationLock` 列出工作区锁中的相关包，可能包含未使用的成员。版本不一致值得核查，仅凭锁文件不能断定实际链接了哪个运行时。
* `toolchain.host` 来自生成宿主的 Cargo 构建产物，包含命中缓存的依赖。空值表示本次操作未检查这些产物。核对 Ruvue 各包和 CLI 的版本，必要时安装匹配的 CLI。宿主源码身份使用 `check --ui --expect-host` 核对。
* `host.complexScripts.available` 核对 Ruvis 的 SkParagraph 和 ICU 数据能力。`enabled` 核对两个 Skia 包启用 `textlayout` 且未内嵌 ICU。Windows 下 `host.icuData` 记录数据文件名、大小和 SHA-256。默认数据配置为 `zh-en`。宿主缓存区分数据配置和 `--complex-scripts` 请求。分词、字体及输入法仍需运行验证。

## 兼容性与常见问题

先用与项目一致的 CLI 查询 `ruvue capabilities --json`，再按问题找对应契约。浏览器对照只能说明被测场景的差异。

| 现象 | 排查顺序 |
|---|---|
| 构建或组件导入失败 | 用 `ruvue metadata --json` 找到入口和直接依赖，再用 `ruvue exports kit --json` 核对公开名。将 kit 换成项目别名。见[模块规则](../modules.zh-CN.md)。 |
| HTML 属性或 Vue 指令被拒绝 | 先查[元素](../reference/elements.zh-CN.md)，再按语言核对[模板](templates.zh-CN.md)和 `rustView`。组件还需检查属性声明与根节点透传。 |
| CSS 已加载但外观不符 | 先查[声明矩阵](../reference/css.zh-CN.md)，再查[取值限制](../css-scope.zh-CN.md)、选择器、层叠、继承和布局。区分导入成功与像素一致。 |
| 点击无效或无法取消 | 查[事件接口](../reference/events.zh-CN.md)、处理器签名、禁用状态和传播阶段。事后通知不能撤销已执行的默认行为。 |
| 脚本查不到元素或尺寸 | 区分未挂载、无匹配与布局尚未交付。按 [Web API](../script-api.zh-CN.md) 核对时序和引擎。 |
| 保存后没有变化 | 确认处于 `--watch` 会话，检查[热更新](reload.zh-CN.md)诊断和宿主指纹，再决定是否重启。 |

### 一次编译多个场景

使用 `ruvue test App.rv --matrix cases.json --json` 编译一个入口，每个场景启动独立的宿主进程。
同一次运行只能选择 `--matrix` 或 `--scenario`。场景路径均相对于工作目录。

```json
[
  {"id":"day","scenario":"open.json","theme":"light","scale":1},
  {"id":"night","scenario":"open.json","theme":"dark","scale":2}
]
```

每项都需要唯一的非空 ID 和场景路径。各项可独立覆盖 theme、motion、width、height 和 scale。
保留各档截图时，请在场景中指定不同输出路径。命令在编译前检查矩阵格式。
某项失败后仍会运行后续场景。`cases` 内每项包含 `id`、`exitCode` 和原单场景报告 `result`。
任意一项失败时，整个命令返回失败。
使用 `--matrix` 时忽略包清单中的默认场景，每项单独指定场景。

核对 DPI 时，请记录浏览器设置，并另建矩阵项指定 `pixelGrid`。
`"logical"` 在逻辑像素网格上计算 CSS 边框和标签基线，对应系统 100% 下只模拟页面倍率。
`"device"` 按显示设备网格计算边框、视口吸附和标签绘制度量，需要 Ruvis `device-pixel-grid=1`。
启用 Ruvis `page-pixel-grid=1` 后，逻辑网格也用于计算网页编辑框列宽、行度量和输入时的水平滚动位置，字形仍按目标分辨率绘制。
两者均不改动画面尺寸和媒体查询。无窗预览省略此项时默认使用逻辑网格，桌面窗口保持原有行为。
早期预览曾按设备计算边框、按逻辑像素计算标签。特别是在分数倍率下，应将那批记录单列。
