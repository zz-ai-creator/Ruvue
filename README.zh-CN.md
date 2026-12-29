<p align="center"><img src="docs/media/icon.svg" width="80" height="80" alt="Ruvue"></p>

# Ruvue

**用 Rust、Vue 风格模板和 CSS 构建响应式原生应用。**

<sub>由 OpenAI Codex 实现。</sub>

> [!TIP]
> **用原生 Rust 或 TypeScript 脚本开发桌面应用，也可以在同一项目中混用两种组件。**
>
> **Rufluent** 是用 **Rust** 实现的 Ruvue 原生组件库，致力于在原生界面中还原 **Fluent UI React v9** 的视觉与交互。以按钮和输入框为例，除了字号、间距、圆角和主题配色，还会逐项对照悬停、按下、键盘聚焦和禁用时的表现。
>
> **更喜欢纯 CSS？** 试试 [daisyUI](examples/css-gallery/Daisy.rv) 和 [Tailwind CSS](examples/css-gallery/Tailwind.rv)。下方的 [Pulse 看板](examples/dashboard/App.rv)用 Rust 处理交互，用本地 daisyUI 样式表提供主题、按钮和徽章，运行时无需 JavaScript 引擎。
>
> [选择组件与样式 →](#组件与样式)

Ruvue 是以 Rust 为核心的声明式 UI 框架。在 `.rv` 文件中描述界面，用 Rust 改变应用状态，Ruvue 自动更新绑定的内容。[Ruvis](https://github.com/zz-ai-creator/Ruvis) 直接渲染原生窗口，无需 WebView。

**原生 Rust** 将组件逻辑编译为本机代码，纯 Rust 应用无需 JavaScript 引擎。**TypeScript 脚本**通过 QuickJS 或 V8 执行，支持可擦除的类型语法。两种方式共用 Vue 风格模板、CSS 和原生渲染，也支持 JavaScript。

[English](README.md) · [快速开始](#快速开始) · [示例](examples/README.zh-CN.md) · [VS Code](#vs-code) · [架构](#架构) · [文档](docs/README.zh-CN.md) · [组件与样式](#组件与样式)

[![Pulse 深色音乐看板，展示播放量、收听时长、收藏趋势与设备占比](docs/media/dashboard-dark.png)](examples/dashboard/App.rv)

**Pulse Dashboard** · Rust + daisyUI　[源码](examples/dashboard/App.rv) · [复现封面](examples/dashboard/showcase.json) · [浅色与窄屏效果](examples/README.zh-CN.md#pulse-dashboard)

## 为什么选择 Ruvue

**[用状态驱动界面](docs/guide/templates.zh-CN.md)。** 在 Pulse 中点击柱状图下的某一天，Rust 方法 `choose` 更新 `selected`。柱状图随之高亮当天的数据，`{{ detail }}` 同时显示当天的播放量、时长与收藏数。

**在运行中调整界面。** 开启 `--watch` 后，兼容的模板和 CSS 修改可保留组件状态，无需重新编译 Rust、链接或重启进程。即使一次更新被拒绝，修正错误前仍可操作原界面。

| 开发需求 | 现有能力 |
|---|---|
| 组件复用 | 用 Rust 结构体和方法定义行为，通过[类型化属性、模型、插槽与事件](docs/guide/components.zh-CN.md)组合组件，跨 Cargo 包复用。 |
| 原生交互 | [表单与对话框](docs/guide/testing.zh-CN.md)支持文本编辑、选区、键盘焦点、无障碍名称和模态交互。 |
| 事件与 Web API | 处理[捕获、冒泡与取消](docs/reference/events.zh-CN.md)，通过[宿主 API](docs/guide/script-host.zh-CN.md)查询元素、移动焦点和读取布局。 |
| 自定义图形 | 用 [`canvas`、`drawing` 和 `surface`](docs/guide/graphics.zh-CN.md)分别承载即时绘图、可命中测试的保留式图形对象和外部渲染帧。 |
| 样式设计 | 组合使用作用域 CSS、共享样式表和[第三方 CSS 库](docs/compatibility/libraries.zh-CN.md)。 |
| 自动化与 AI 编程 | [通过 CLI](docs/guide/tooling.zh-CN.md)查询能力、读取 JSON 诊断、重放交互、断言焦点和值，并采集截图。 |

## 快速开始

[0.2 安装与 Cargo 集成](docs/guide/install.zh-CN.md) · [crates.io 上的 CLI](https://crates.io/crates/ruvue-cli/0.2.0) · [Rust API](https://docs.rs/ruvue/0.2.0/ruvue/)

当前开发版使用仓库内 `vendor/ruvis` 的 Ruvis 快照。Windows 下需将生成的 `icudtl.dat` 与可执行文件一同交付到同一目录。CLI 在生成宿主前核对源码指纹。该快照尚无对应的公开发行包。

准备稳定版 Rust、Cargo 和桌面链接器，在仓库根目录运行 Pulse。首次启动可能需要下载依赖并构建原生宿主。[安装与排错](docs/guide/start.zh-CN.md)

```sh
cargo build --locked -p ruvue-cli
target/debug/ruvue run examples/dashboard/App.rv --watch
```

点击 **Dark theme**，再选 **Previous week**，即可复现封面。点击柱下的星期按钮查看明细，缩窄窗口观察卡片重排。数据来自两周固定样本。

要创建自己的 Rust 工程，先把 `target/debug` 的绝对路径加入 `PATH`，再执行以下命令。

```sh
ruvue new Desk
cd Desk
ruvue run --watch
```

## 单文件组件

`.rv` 将模板、脚本与样式放在同一个文件中。默认使用 `<script lang="rust">`，也可以选择 `<script setup lang="ts">` 或 JavaScript。[查看 Rust 与 TypeScript 对照](examples/README.zh-CN.md#组件写法) · [模板与响应式数据](docs/guide/templates.zh-CN.md)

**事件处理。** `@click="save"` 将事件传给方法。调用无参方法时写 `@click="save()"`。组件声明的自定义事件将参数传给直接父组件。

**混合模式。** [TypeScript 父组件](apps/cli/tests/fixtures/rust/mixed/App.rv)向 [Rust 编辑器](apps/cli/tests/fixtures/rust/mixed/ClearField.rv)传入标签。用户点击 Clear 后，编辑器通过事件传回清空前的值，由父组件显示。[脚本支持范围](docs/guide/scripts.zh-CN.md)

## CSS 生态

**[daisyUI](https://daisyui.com/)** 用 `class="btn btn-primary"` 就能设置主按钮样式。[Pulse](examples/dashboard/App.rv) 只引入浅色主题、深色主题、按钮和徽章的 CSS。切换主题时，Rust 仍保留选中的周和日期。

**[Tailwind CSS](https://tailwindcss.com/)** 用工具类组合样式。例如，`px-4 py-2 rounded-lg bg-blue-600 text-white` 为按钮设置内边距、圆角、蓝色背景和白色文字。先用 Tailwind CLI 扫描模板生成 CSS，新增工具类后重新生成样式表。

在 `.rv` 中用 `<style src="./app.css"></style>` 加载本地文件。Ruvue 将支持的 CSS 子集渲染为原生界面。[准备 CSS 图库](examples/css-gallery/README.md) · [六库与 Chrome 的对照及已知差异](docs/compatibility/libraries.zh-CN.md)

## VS Code

使用 [Ruvue 插件](editors/vscode/README.md)在 VS Code 中高亮显示并直接预览 `.rv` 文件。[安装 VSIX](docs/guide/vscode.zh-CN.md) 后打开文件，点击预览图标或执行 **Ruvue: Open Design Preview to the Side**。

静态 HTML 预览可显示尚未保存的模板和本地 CSS 修改，不执行工程脚本。使用 `ruvue run --watch` 验证原生渲染、输入和应用行为。

## 架构

视图文档与编译后的 Rust 逻辑分离。Rust 事件处理函数直接执行，只有脚本组件需要 QuickJS 或 V8。两条路径共用组件模型和 Ruvis 渲染引擎。

```mermaid
flowchart TD
    RV[".rv 单文件组件"] --> View["模板与 CSS"]
    RV --> Rust["Rust · 默认"]
    RV --> Script["TS / JS · 可选"]
    View --> Doc["编译生成的视图文档"]
    Rust --> Native["编译后的 Rust 函数"]
    Script --> VM["QuickJS / V8"]
    Doc --> Runtime["Ruvue · 响应式绑定与组件"]
    Native --> Runtime
    VM --> Runtime
    Runtime --> Ruvis["Ruvis · 布局、文字、绘制与输入"]
```

### 保存后会发生什么

在兼容的 `--watch` 会话中，首次构建会准备原生宿主。之后的更新取决于改动内容。

| 改动 | Rust 编译与链接 | 宿主重启 | 状态 |
|---|---|---|---|
| 模板或 CSS | 无需 | 无需 | 组件身份兼容时保留状态。 |
| 受支持的 TS / JS setup 逻辑 | 无需 | 无需 | 受影响的实例重新挂载，修改根脚本会重置根状态。 |
| Rust 逻辑或原生依赖 | 按需重新构建 | 需要 | 开启新会话。 |

切换引擎或修改组件注册表也需要重启。[热更新与错误恢复](docs/guide/reload.zh-CN.md)

## 文档与平台支持

[文档首页](docs/README.zh-CN.md) · [模板](docs/guide/templates.zh-CN.md) · [组件 API](docs/native-views.zh-CN.md) · [标签](docs/reference/elements.zh-CN.md) · [CSS 矩阵](docs/reference/css.zh-CN.md) · [CLI 与 AI](docs/guide/tooling.zh-CN.md) · [能力清单 JSON](docs/reference/capabilities.json)

<details>
<summary>展开 76 个标签的分类索引</summary>

| 分类 | 标签 |
|---|---|
| 窗口与布局 | [`window`](docs/reference/elements.zh-CN.md#window) [`div`](docs/reference/elements.zh-CN.md#div) [`section`](docs/reference/elements.zh-CN.md#section) [`article`](docs/reference/elements.zh-CN.md#article) [`header`](docs/reference/elements.zh-CN.md#header) [`footer`](docs/reference/elements.zh-CN.md#footer) [`main`](docs/reference/elements.zh-CN.md#main) [`aside`](docs/reference/elements.zh-CN.md#aside) [`figure`](docs/reference/elements.zh-CN.md#figure) [`figcaption`](docs/reference/elements.zh-CN.md#figcaption) [`blockquote`](docs/reference/elements.zh-CN.md#blockquote) [`address`](docs/reference/elements.zh-CN.md#address) [`hgroup`](docs/reference/elements.zh-CN.md#hgroup) [`dl`](docs/reference/elements.zh-CN.md#dl) [`dt`](docs/reference/elements.zh-CN.md#dt) [`dd`](docs/reference/elements.zh-CN.md#dd) [`search`](docs/reference/elements.zh-CN.md#search) [`ul`](docs/reference/elements.zh-CN.md#ul) [`ol`](docs/reference/elements.zh-CN.md#ol) [`li`](docs/reference/elements.zh-CN.md#li) |
| 文字与导航 | [`nav`](docs/reference/elements.zh-CN.md#nav) [`a`](docs/reference/elements.zh-CN.md#a) [`text`](docs/reference/elements.zh-CN.md#text) [`span`](docs/reference/elements.zh-CN.md#span) [`strong`](docs/reference/elements.zh-CN.md#strong) [`b`](docs/reference/elements.zh-CN.md#b) [`em`](docs/reference/elements.zh-CN.md#em) [`i`](docs/reference/elements.zh-CN.md#i) [`u`](docs/reference/elements.zh-CN.md#u) [`ins`](docs/reference/elements.zh-CN.md#ins) [`small`](docs/reference/elements.zh-CN.md#small) [`mark`](docs/reference/elements.zh-CN.md#mark) [`code`](docs/reference/elements.zh-CN.md#code) [`kbd`](docs/reference/elements.zh-CN.md#kbd) [`samp`](docs/reference/elements.zh-CN.md#samp) [`var`](docs/reference/elements.zh-CN.md#var) [`cite`](docs/reference/elements.zh-CN.md#cite) [`abbr`](docs/reference/elements.zh-CN.md#abbr) [`time`](docs/reference/elements.zh-CN.md#time) [`data`](docs/reference/elements.zh-CN.md#data) [`dfn`](docs/reference/elements.zh-CN.md#dfn) [`p`](docs/reference/elements.zh-CN.md#p) [`br`](docs/reference/elements.zh-CN.md#br) [`hr`](docs/reference/elements.zh-CN.md#hr) [`h1`](docs/reference/elements.zh-CN.md#h1) [`h2`](docs/reference/elements.zh-CN.md#h2) [`h3`](docs/reference/elements.zh-CN.md#h3) [`h4`](docs/reference/elements.zh-CN.md#h4) [`h5`](docs/reference/elements.zh-CN.md#h5) [`h6`](docs/reference/elements.zh-CN.md#h6) |
| 表格 | [`table`](docs/reference/elements.zh-CN.md#table) [`thead`](docs/reference/elements.zh-CN.md#thead) [`tbody`](docs/reference/elements.zh-CN.md#tbody) [`tr`](docs/reference/elements.zh-CN.md#tr) [`th`](docs/reference/elements.zh-CN.md#th) [`td`](docs/reference/elements.zh-CN.md#td) |
| 表单与状态 | [`form`](docs/reference/elements.zh-CN.md#form) [`label`](docs/reference/elements.zh-CN.md#label) [`input`](docs/reference/elements.zh-CN.md#input) [`textarea`](docs/reference/elements.zh-CN.md#textarea) [`button`](docs/reference/elements.zh-CN.md#button) [`switch`](docs/reference/elements.zh-CN.md#switch) [`select`](docs/reference/elements.zh-CN.md#select) [`option`](docs/reference/elements.zh-CN.md#option) [`progress`](docs/reference/elements.zh-CN.md#progress) [`fieldset`](docs/reference/elements.zh-CN.md#fieldset) [`legend`](docs/reference/elements.zh-CN.md#legend) [`output`](docs/reference/elements.zh-CN.md#output) [`details`](docs/reference/elements.zh-CN.md#details) [`summary`](docs/reference/elements.zh-CN.md#summary) |
| 浮层与图形 | [`dialog`](docs/reference/elements.zh-CN.md#dialog) [`img`](docs/reference/elements.zh-CN.md#img) [`svg`](docs/reference/elements.zh-CN.md#svg) [`canvas`](docs/reference/elements.zh-CN.md#canvas) [`drawing`](docs/reference/elements.zh-CN.md#drawing) [`surface`](docs/reference/elements.zh-CN.md#surface) |

</details>

桌面构建默认使用 `--renderer software`。在 **Windows** 上，`--renderer gpu` 向 Ruvis 请求 GPU 加速，由 Ruvis 选择图形后端和设备。实测条件见[平台验证与性能数据](docs/guide/platforms.zh-CN.md)。当前报告仅覆盖 Windows。

## 组件与样式

| 开发需求 | 推荐入口 |
|---|---|
| Fluent 风格的表单 | Rufluent 以 Fluent UI React v9 为对照，用 `RButton`、`RInput` 等组件组合按钮和输入框，统一表单的外观与交互反馈。 |
| 支持深浅主题的看板 | 先看 [daisyUI 按钮与徽章](examples/css-gallery/Daisy.rv)，再看 [Pulse](examples/dashboard/App.rv) 如何切换主题。 |
| 自定义布局和视觉细节 | 用 [Tailwind CSS 示例](examples/css-gallery/Tailwind.rv)对照不同间距、配色和禁用状态。 |
| 自建组件库 | 将[类型化组件](docs/guide/components.zh-CN.md)与[共享样式](docs/stylesheets.zh-CN.md)组合，通过 [Cargo 源码包](docs/source-packages.zh-CN.md)复用。 |

## 生态与许可

[Ruvis](https://github.com/zz-ai-creator/Ruvis) 提供原生渲染引擎。

[贡献指南](AGENTS.md) · [文档索引](docs/archive.zh-CN.md) · [MITNC-1.0 许可](LICENSE) · [分发说明](docs/licensing.zh-CN.md)
