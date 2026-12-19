<p align="center"><img src="docs/media/icon.svg" width="80" height="80" alt="Ruvue"></p>

# Ruvue

**用 Rust、Vue 风格模板和 CSS 构建响应式原生应用。**

<sub>由 OpenAI Codex 实现。</sub>

Ruvue 是以 Rust 为核心的声明式 UI 框架。在 `.rv` 文件中描述界面，用 Rust 改变应用状态，Ruvue 自动更新绑定的内容。[Ruvis](https://github.com/zz-ai-creator/Ruvis) 直接渲染原生窗口，无需 WebView。

**纯 Rust 应用无需 JavaScript 引擎。** 也可以用 TypeScript 或 JavaScript 编写组件，在同一工程中与 Rust 组件混用。

[English](README.md) · [快速开始](#快速开始) · [Studio](#示例与-css-生态) · [示例](examples/README.zh-CN.md) · [VS Code](#vs-code) · [架构](#架构) · [文档](docs/README.zh-CN.md) · [路线图](#路线图)

[![Still 专注计时器，背景为暮色中的山湖](docs/media/focus.png)](examples/focus/App.rv)

**Still** · 纯 Rust 专注计时器，使用 [Tailwind CSS 工具类](examples/focus/utilities.css)布局。 [源码](examples/focus/App.rv) · [交互测试](examples/focus/test.json) · [复现截图](examples/focus/showcase.json)

## 为什么选择 Ruvue

**用状态驱动界面。** 在 Still 中，Rust 定时任务更新 `seconds`，`display` 方法把秒数格式化为倒计时，模板中的 `{{ display }}` 随之更新。条件渲染、带键列表和表单绑定也沿用这套方式。

**在运行中调整界面。** 开启 `--watch` 后，兼容的模板和 CSS 修改可保留组件状态，无需重新编译 Rust、链接或重启进程。即使一次更新被拒绝，修正错误前仍可操作原界面。

| 开发需求 | 现有能力 |
|---|---|
| 组件复用 | 用 Rust 结构体和方法定义行为，通过[类型化属性、模型、插槽与事件](docs/guide/components.zh-CN.md)组合组件，跨 Cargo 包复用。 |
| 原生交互 | [表单与对话框](docs/guide/testing.zh-CN.md)支持文本编辑、选区、键盘焦点、无障碍名称和模态交互。 |
| 自定义图形 | 用 [`canvas`、`drawing` 和 `surface`](docs/guide/graphics.zh-CN.md)分别承载即时绘图、可命中测试的保留式图形对象和外部渲染帧。 |
| 样式设计 | 组合使用作用域 CSS、共享样式表和[第三方 CSS 库](docs/compatibility/libraries.zh-CN.md)。 |
| 自动化与 AI 编程 | [通过 CLI](docs/guide/tooling.zh-CN.md)查询能力、读取 JSON 诊断、重放交互、断言焦点和值，并采集截图。 |

## 快速开始

准备稳定版 Rust、Cargo 和桌面链接器，在仓库根目录运行 Still。首次启动可能需要下载依赖并构建原生宿主。[安装与排错](docs/guide/start.zh-CN.md)

```sh
cargo build --locked -p ruvue-cli
target/debug/ruvue run examples/focus/App.rv --watch
```

点击 **Start**，再点击 **Pause**。打开 [App.rv](examples/focus/App.rv)，将 `.actions` 的 `gap` 从 `16px` 改成 `24px` 并保存。按钮间距随即增大，再点 **Start** 即可从暂停的时间继续。

要创建自己的 Rust 工程，先把 `target/debug` 的绝对路径加入 `PATH`，再执行以下命令。

```sh
ruvue new Desk
cd Desk
ruvue run --watch
```

## 单文件组件

`.rv` 将模板、行为和样式放在一个文件里。这个[计数器](examples/rust-counter/Counter.rv)将按钮绑定到 Rust 方法，同时显示原始状态和计算值。

<details>
<summary>Rust · 展开完整计数器和作用域样式</summary>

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

[查看计数器测试](examples/rust-counter/test.json)

</details>

<details>
<summary>Rust 与 TypeScript · 对比同一个按钮的两种写法</summary>

[**Rust**](examples/languages/Rust.rv)

```vue
<template>
  <window title="Counter" width="320px" height="180px">
    <button @click="add">Count {{ count }}</button>
  </window>
</template>
<script lang="rust">
#[derive(Default)]
struct State {
    count: i32,
}

impl State {
    fn add(&mut self) {
        self.count += 1;
    }
}
</script>
```

[**TypeScript**](examples/languages/TypeScript.rv)

```vue
<template>
  <window title="Counter" width="320px" height="180px">
    <button @click="add">Count {{ count }}</button>
  </window>
</template>
<script setup lang="ts">
const count = ref(0)
function add(): void {
    count.value++
}
</script>
```

两者使用[同一套测试](examples/languages/test.json)。[更多语法对照](docs/reference/syntax.zh-CN.md)

</details>

**混合模式。** [TypeScript 父组件](apps/cli/tests/fixtures/rust/mixed/App.rv)向 [Rust 编辑器](apps/cli/tests/fixtures/rust/mixed/ClearField.rv)传入标签。用户点击 Clear 后，编辑器通过事件传回清空前的值，由父组件显示。[脚本支持范围](docs/guide/scripts.zh-CN.md)

## 示例与 CSS 生态

### Forma Studio · 矢量海报编辑器

[![Forma Studio 原生窗口，左侧为图层，中间是花卉海报，右侧为选中花朵的颜色、位置与缩放属性](docs/media/studio.png)](examples/studio/App.rv)

**Rust + Drawing**　[组件源码](examples/studio/App.rv) · [交互测试](examples/studio/test.json) · [复现两张截图](examples/studio/showcase.json)

双击黄色雏菊，在右侧换色、移动或缩放，再用 **Undo** 和 **Redo** 比较效果。工具栏的缩放只改变视口，右侧的缩放改变选中对象。Rust 为每条矢量路径分配稳定的 ID，[Drawing](docs/guide/graphics.zh-CN.md) 用它识别双击的对象，缩放后也能选中同一朵花。

<details>
<summary>查看改色、移动雏菊并将视口放大到 110% 后的 Preview 效果</summary>

![Forma Studio 原生预览，紫色雏菊、黄色紫菀和深蓝花瓶](docs/media/studio-preview.png)

</details>

```sh
ruvue run examples/studio/App.rv --watch
```

### 更多示例与样式库

从[任务列表](examples/rust-tasks/App.rv)了解带键列表与子组件事件，在 [Rust 工作台](examples/rust-workbench/README.md)中查看跨包组件复用，或运行[图形示例](apps/cli/tests/fixtures/rust/graphics/App.rv)体验平移、缩放与命中测试。

推荐使用 [Tailwind CSS](https://tailwindcss.com/) 管理布局、间距与字体，用 [daisyUI](https://daisyui.com/) 快速搭配主题、按钮和徽章。在本地生成 CSS 后，用 `<style src="./app.css"></style>` 引入。

<details>
<summary>展开六库原生渲染与 Chrome 对照图 · Tailwind CSS、daisyUI、Bulma、Bootstrap、Pico CSS、Pure.css</summary>

[![Chrome、Ruvue 与像素差异](docs/media/css-gallery.png)](docs/media/css-gallery.png)

</details>

Ruvue 支持部分 HTML 和 CSS。[六库展示](examples/css-gallery/README.md)验证的是具体示例，Pure.css 按钮组布局和 Pico CSS 键盘焦点仍有局部差异。[对照结果与限制](docs/compatibility/libraries.zh-CN.md)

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
<summary>展开 38 个标签的分类索引</summary>

| 分类 | 标签 |
|---|---|
| 窗口与布局 | [`window`](docs/reference/elements.zh-CN.md#window) [`div`](docs/reference/elements.zh-CN.md#div) [`section`](docs/reference/elements.zh-CN.md#section) [`article`](docs/reference/elements.zh-CN.md#article) [`header`](docs/reference/elements.zh-CN.md#header) [`footer`](docs/reference/elements.zh-CN.md#footer) [`main`](docs/reference/elements.zh-CN.md#main) [`aside`](docs/reference/elements.zh-CN.md#aside) |
| 文字与导航 | [`nav`](docs/reference/elements.zh-CN.md#nav) [`a`](docs/reference/elements.zh-CN.md#a) [`text`](docs/reference/elements.zh-CN.md#text) [`span`](docs/reference/elements.zh-CN.md#span) [`strong`](docs/reference/elements.zh-CN.md#strong) [`b`](docs/reference/elements.zh-CN.md#b) [`p`](docs/reference/elements.zh-CN.md#p) [`br`](docs/reference/elements.zh-CN.md#br) [`hr`](docs/reference/elements.zh-CN.md#hr) [`h1`](docs/reference/elements.zh-CN.md#h1) [`h2`](docs/reference/elements.zh-CN.md#h2) [`h3`](docs/reference/elements.zh-CN.md#h3) [`h4`](docs/reference/elements.zh-CN.md#h4) [`h5`](docs/reference/elements.zh-CN.md#h5) [`h6`](docs/reference/elements.zh-CN.md#h6) |
| 表单与状态 | [`form`](docs/reference/elements.zh-CN.md#form) [`label`](docs/reference/elements.zh-CN.md#label) [`input`](docs/reference/elements.zh-CN.md#input) [`textarea`](docs/reference/elements.zh-CN.md#textarea) [`button`](docs/reference/elements.zh-CN.md#button) [`switch`](docs/reference/elements.zh-CN.md#switch) [`select`](docs/reference/elements.zh-CN.md#select) [`option`](docs/reference/elements.zh-CN.md#option) [`progress`](docs/reference/elements.zh-CN.md#progress) |
| 浮层与图形 | [`dialog`](docs/reference/elements.zh-CN.md#dialog) [`img`](docs/reference/elements.zh-CN.md#img) [`svg`](docs/reference/elements.zh-CN.md#svg) [`canvas`](docs/reference/elements.zh-CN.md#canvas) [`drawing`](docs/reference/elements.zh-CN.md#drawing) [`surface`](docs/reference/elements.zh-CN.md#surface) |

</details>

当前公开的桌面实测覆盖 **Windows**，包含软件渲染和 GLES 测试。详见[平台验证与性能数据](docs/guide/platforms.zh-CN.md)。macOS 和 Linux 桌面端尚未在此验证。

## 路线图

上文介绍的是已实现的能力，具体范围以参考手册为准。以下是后续计划与试验方向。

| 状态 | 方向 |
|---|---|
| 下一步 | [分离控件行为与外观](docs/m29-declarative.zh-CN.md)，补齐[CSS 布局与继承缺口](docs/css-compat-issues.zh-CN.md)。 |
| 已规划 | [可选国际化模块](docs/i18n-plan.zh-CN.md)，支持语言切换与回退。 |
| 已有原型，暂缓推进 | [大列表窗口化](docs/m22-windowing.zh-CN.md)的键盘交互、正式运行时接入与 GPU 实窗性能验证。 |
| 暂缓 | [长会话稳定性优化](docs/m28-runtime-stability.zh-CN.md)，包括 V8 内存增长和热更新延迟长尾。 |

## 生态与许可

[Ruvis](https://github.com/zz-ai-creator/Ruvis) 提供原生渲染引擎。[Rufluent](https://github.com/zz-ai-creator/Rufluent) 为 Ruvue 提供 Fluent UI 组件。

[贡献指南](AGENTS.md) · [历史文档](docs/archive.zh-CN.md) · [MIT 许可](LICENSE) · [分发说明](docs/licensing.zh-CN.md)
