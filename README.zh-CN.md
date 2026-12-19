<p align="center"><img src="docs/media/icon.svg" width="80" height="80" alt="Ruvue"></p>

# Ruvue

**Ruvue 是以 Rust 为首选开发语言的响应式原生 UI 框架。**

<sub>由 OpenAI Codex 实现。</sub>

用 Vue 风格的模板和 CSS 描述界面，状态变化时，Ruvue 自动更新绑定的内容。例如在[专注计时器](examples/focus/App.rv)中，Rust 定时任务每秒更新 `seconds`，模板里的 `{{ display }}` 就会显示新的倒计时，无需手动设置文本。

一个 `.rv` 文件可以把模板、样式和脚本写在一起。默认用 [Rust](examples/languages/Rust.rv) 编写组件，也可以用 [TypeScript](examples/languages/TypeScript.rv) 或 JavaScript。**混合模式**下，[TypeScript 父组件](apps/cli/tests/fixtures/rust/mixed/App.rv)可以导入 [Rust 子组件](apps/cli/tests/fixtures/rust/mixed/ClearField.rv)，通过带类型的属性和事件传递数据。

[Ruvis](https://github.com/zz-ai-creator/Ruvis) 直接负责布局、文字、绘制和输入。桌面应用无需 WebView，纯 Rust 应用无需携带 JavaScript 引擎。

**应用运行时即可修改模板和样式。** 保存后窗口原地更新，保留兼容的 Rust 状态，无需重新编译 Rust、链接或重启进程。

[English](README.md) · [快速开始](#快速开始) · [技术文档](docs/README.zh-CN.md) · [标签参考](docs/reference/elements.zh-CN.md) · [CSS 参考](docs/reference/css.zh-CN.md) · [示例](examples/README.md)

[![Still 专注计时器，暮色山湖前的 25 分钟倒计时](docs/media/focus.png)](examples/focus/App.rv)

**Still · 专注计时器**　使用 Rust 开发，采用 [Tailwind CSS](examples/focus/utilities.css) 工具类布局。

[查看 Rust 组件](examples/focus/App.rv) · [交互测试](examples/focus/test.json) · [复现截图](examples/focus/showcase.json)

在 25 分钟专注、5 分钟短休和 15 分钟长休之间切换。点击 Start 开始倒计时，试试在暂停时修改按钮样式，再继续计时。

```sh
ruvue run examples/focus/App.rv --watch
```

## 在 VS Code 直接预览 .rv 文件

Ruvue 提供 **VS Code 插件**，支持语法高亮和并排设计预览。[从 VSIX 安装](docs/guide/vscode.zh-CN.md)后打开 `.rv`，点击编辑器右上角的预览图标，或运行 **Ruvue: Open Design Preview to the Side**。编辑模板和 CSS 时，未保存的修改也能实时预览。执行 Rust 和验证原生渲染请用 `ruvue run --watch`。

## 选择样式库

推荐用 [Tailwind CSS](https://tailwindcss.com/) 的工具类控制布局、间距和字体。想快速搭配按钮、徽章和主题，可以从 [daisyUI](https://daisyui.com/) 开始。将生成的 CSS 保存到本地，在 `.rv` 中用 `<style src="./app.css"></style>` 引入。Ruvue 支持部分 CSS，选型前可查看[原生与 Chrome 对照](docs/compatibility/libraries.zh-CN.md)。

## 快速开始

准备稳定版 Rust、Cargo 和桌面链接器，在仓库根目录运行以下命令。首次启动可能需要下载依赖并构建原生宿主。详见[安装与排错](docs/guide/start.zh-CN.md)。

```sh
cargo build --locked -p ruvue-cli
target/debug/ruvue run examples/rust-counter/Counter.rv --watch
```

点击两次 Increment，将 `gap: 8px` 改为 `gap: 16px` 并保存。控件间距会增大，计数仍为 2。

```vue
<template>
  <window title="Counter" width="320px" height="180px">
    <div class="stack">
      <text>Count {{ state }}</text>
      <text>Double {{ doubled }}</text>
      <button @click="increment">Increment</button>
    </div>
  </window>
</template>
<script lang="rust">
type State = i32;

fn increment(n: &mut State) {
    *n = n.saturating_add(1);
}

fn doubled(n: &State) -> i32 {
    n.saturating_mul(2)
}
</script>
<style scoped>
.stack { display: flex; flex-direction: column; gap: 8px; padding: 16px; }
</style>
```

[完整源码](examples/rust-counter/Counter.rv) · [测试场景](examples/rust-counter/test.json)

## 核心特性

| 需求 | Ruvue 提供的能力 |
|---|---|
| 复用界面 | [组件](docs/guide/components.zh-CN.md)支持类型化属性、模型、插槽、事件和生命周期 |
| 响应数据变化 | [模板表达式](docs/guide/templates.zh-CN.md)、条件分支与带键列表 |
| 表单 | 原生编辑、焦点、标签、选择及[无障碍测试](docs/guide/testing.zh-CN.md) |
| 自定义图形 | [Canvas、Drawing 和 Surface](docs/guide/graphics.zh-CN.md) 分别承载即时绘图、保留式对象和外部帧 |
| 自动化 | [CLI 与 AI 工具](docs/guide/tooling.zh-CN.md)提供结构化诊断、能力查询和场景测试 |

## 脚本与热更新

默认使用 Rust。也可以选 JavaScript 或类型可擦除的 TypeScript，搭配 QuickJS 或 V8。[脚本指南](docs/guide/scripts.zh-CN.md)

| 兼容的监听会话中保存的内容 | 更新方式 |
|---|---|
| 模板或 CSS | 原地更新视图，保留兼容状态 |
| TS 或 JS 的 setup | 重新挂载受影响的脚本实例，无需重新编译、链接或重启原生宿主 |
| Rust 代码、引擎或原生依赖 | 重启会话，按需重新构建受影响的原生代码 |

`run --watch` 和 `preview --watch` 都支持热更新。详见[状态保留与错误恢复](docs/guide/reload.zh-CN.md)。

## 标签与 CSS

查阅 [38 个标签契约](docs/reference/elements.zh-CN.md)，包括 `input`、`select`、`progress`、`nav` 和 `strong`。[CSS 矩阵](docs/reference/css.zh-CN.md)按元素和具体取值列出测试结果。Ruvue 支持 HTML 和 CSS 的一部分。[六库展示](docs/compatibility/libraries.zh-CN.md)并排展示 Chrome、原生输出和局部差异。

| 分类 | 标签 |
|---|---|
| 窗口与布局 | [`window`](docs/reference/elements.zh-CN.md#window) [`div`](docs/reference/elements.zh-CN.md#div) [`section`](docs/reference/elements.zh-CN.md#section) [`article`](docs/reference/elements.zh-CN.md#article) [`header`](docs/reference/elements.zh-CN.md#header) [`footer`](docs/reference/elements.zh-CN.md#footer) [`main`](docs/reference/elements.zh-CN.md#main) [`aside`](docs/reference/elements.zh-CN.md#aside) |
| 文字与导航 | [`nav`](docs/reference/elements.zh-CN.md#nav) [`a`](docs/reference/elements.zh-CN.md#a) [`text`](docs/reference/elements.zh-CN.md#text) [`span`](docs/reference/elements.zh-CN.md#span) [`strong`](docs/reference/elements.zh-CN.md#strong) [`b`](docs/reference/elements.zh-CN.md#b) [`p`](docs/reference/elements.zh-CN.md#p) [`br`](docs/reference/elements.zh-CN.md#br) [`hr`](docs/reference/elements.zh-CN.md#hr) [`h1`](docs/reference/elements.zh-CN.md#h1) [`h2`](docs/reference/elements.zh-CN.md#h2) [`h3`](docs/reference/elements.zh-CN.md#h3) [`h4`](docs/reference/elements.zh-CN.md#h4) [`h5`](docs/reference/elements.zh-CN.md#h5) [`h6`](docs/reference/elements.zh-CN.md#h6) |
| 表单与状态 | [`form`](docs/reference/elements.zh-CN.md#form) [`label`](docs/reference/elements.zh-CN.md#label) [`input`](docs/reference/elements.zh-CN.md#input) [`textarea`](docs/reference/elements.zh-CN.md#textarea) [`button`](docs/reference/elements.zh-CN.md#button) [`switch`](docs/reference/elements.zh-CN.md#switch) [`select`](docs/reference/elements.zh-CN.md#select) [`option`](docs/reference/elements.zh-CN.md#option) [`progress`](docs/reference/elements.zh-CN.md#progress) |
| 浮层与图形 | [`dialog`](docs/reference/elements.zh-CN.md#dialog) [`img`](docs/reference/elements.zh-CN.md#img) [`svg`](docs/reference/elements.zh-CN.md#svg) [`canvas`](docs/reference/elements.zh-CN.md#canvas) [`drawing`](docs/reference/elements.zh-CN.md#drawing) [`surface`](docs/reference/elements.zh-CN.md#surface) |

## 平台与性能

本次实测环境为 Windows 桌面，CLI 列出软件和 GLES 渲染器。[平台验证](docs/guide/platforms.zh-CN.md)区分实窗和离线渲染。

在 Windows 上对[原生控件示例](examples/rust-counter/Tags.rv)连续修改模板和 CSS，30 次实测从保存到自动化检测到变化的**中位数为 225 毫秒，P95 为 243 毫秒**，含文件监听和轮询。[测量方法与长会话结果](docs/guide/platforms.zh-CN.md)

## 生态与许可

[Ruvis](https://github.com/zz-ai-creator/Ruvis) 提供渲染引擎。[Rufluent](https://github.com/zz-ai-creator/Rufluent) 是独立组件库。[贡献指南](AGENTS.md) · [历史文档](docs/archive.zh-CN.md) · [MIT 许可](LICENSE) · [分发说明](docs/licensing.zh-CN.md)。
