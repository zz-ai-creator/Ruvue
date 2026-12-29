# 原生示例

[English](README.md) · [安装](../docs/guide/start.zh-CN.md) · [语法对照](../docs/reference/syntax.zh-CN.md)

[Pulse Dashboard](#pulse-dashboard) · [Forma Studio](#forma-studio) · [Still](#still) · [组件写法](#组件写法)

[运费估算](shipping/src/App.rv) · [独立业务规则](shipping/rates/src/lib.rs) · [UI 优先工作流](../docs/guide/reload.zh-CN.md)

## Pulse Dashboard

**Rust + daisyUI** · 音乐数据看板　[组件源码](dashboard/App.rv) · [交互测试](dashboard/test.json) · [布局验证与截图复现](dashboard/README.md)

[![Pulse 浅色宽屏看板，显示播放量、收听时长、收藏趋势、每日柱状图和设备占比](../docs/media/dashboard.png)](dashboard/App.rv)

选择 **Previous week**，观察两周示例数据如何驱动指标、趋势线和设备环形图。点击柱下的星期按钮可查看当日明细。切换 **Dark theme** 时，当前周次和选中的日期都会保留。

Rust 用 `CanvasSource` 绘制趋势线和环形图，`data-theme` 切换 daisyUI 的浅色和深色主题。窗口宽度不超过 960px 时，图表改为上下排列。不超过 640px 时，指标卡也改为单列。

<details>
<summary>查看深色主题和窄屏布局 · 1120px、760px、390px</summary>

![Pulse 深色宽屏，显示上一周的数据](../docs/media/dashboard-dark.png)

<img src="../docs/media/dashboard-760.png" width="58%" alt="760px 窗口，设备图表位于柱状图下方"> <img src="../docs/media/dashboard-390.png" width="30%" alt="390px 窗口，指标卡和图表均为单列">

</details>

```sh
ruvue run examples/dashboard/App.rv --watch
```

## Forma Studio

[![Forma Studio 原生窗口，左侧为图层，中间是花卉海报，右侧为选中花朵的颜色、位置与缩放属性](../docs/media/studio.png)](studio/App.rv)

**Rust + Drawing**　[组件源码](studio/App.rv) · [交互测试](studio/test.json) · [复现两张截图](studio/showcase.json)

双击黄色雏菊，在右侧换色、移动或缩放，再用 **Undo** 和 **Redo** 比较效果。工具栏的缩放只改变视口，右侧的缩放改变选中对象。Rust 为每条矢量路径分配稳定的 ID，[Drawing](../docs/guide/graphics.zh-CN.md) 用它识别双击的对象，缩放后也能选中同一朵花。

<details>
<summary>查看改色、移动雏菊并将视口放大到 110% 后的 Preview 效果</summary>

![Forma Studio 原生预览，紫色雏菊、黄色紫菀和深蓝花瓶](../docs/media/studio-preview.png)

</details>

```sh
ruvue run examples/studio/App.rv --watch
```

## Still

[![Still 专注计时器，背景为暮色中的山湖](../docs/media/focus.png)](focus/App.rv)

**Still** · 纯 Rust 专注计时器，使用 [Tailwind CSS 工具类](focus/utilities.css)布局。 [源码](focus/App.rv) · [交互测试](focus/test.json) · [复现截图](focus/showcase.json)

```sh
ruvue run examples/focus/App.rv --watch
```

## CSS 库对照

从[任务列表](rust-tasks/App.rv)了解带键列表与子组件事件，在 [Rust 工作台](rust-workbench/README.md)中查看跨包组件复用，或运行[图形示例](../apps/cli/tests/fixtures/rust/graphics/App.rv)体验平移、缩放与命中测试。

推荐使用 [Tailwind CSS](https://tailwindcss.com/) 管理布局、间距与字体，用 [daisyUI](https://daisyui.com/) 快速搭配主题、按钮和徽章。在本地生成 CSS 后，用 `<style src="./app.css"></style>` 引入。

<details>
<summary>展开六库原生渲染与 Chrome 对照图 · Tailwind CSS、daisyUI、Bulma、Bootstrap、Pico CSS、Pure.css</summary>

[![Chrome、Ruvue 与像素差异](../docs/media/css-gallery.png)](../docs/media/css-gallery.png)

</details>

Ruvue 支持部分 HTML 和 CSS。[六库展示](css-gallery/README.md)验证的是具体示例，在图示样本中，Pure.css 按钮组已横向排列。Pico CSS 的焦点过渡在按下 Tab 时和稳定后有不同的对照结果。[对照结果与限制](../docs/compatibility/libraries.zh-CN.md)

## 组件写法

`.rv` 将模板、行为和样式放在一个文件里。这个[计数器](rust-counter/Counter.rv)将按钮绑定到 Rust 方法，同时显示原始状态和计算值。

<details>
<summary>Rust · 展开完整计数器和作用域样式</summary>

```vue
<template>
  <window title="Counter" width="320px" height="180px">
    <div class="stack">
      <text>Count {{ state }}</text>
      <text>Double {{ doubled }}</text>
      <button @click="increment()">Increment</button>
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

[查看计数器测试](rust-counter/test.json)

</details>

<details>
<summary>Rust 与 TypeScript · 对比同一个按钮的两种写法</summary>

[**Rust**](languages/Rust.rv)

```vue
<template>
  <window title="Counter" width="320px" height="180px">
    <button @click="add()">Count {{ count }}</button>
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

[**TypeScript**](languages/TypeScript.rv)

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

两者使用[同一套测试](languages/test.json)。[更多语法对照](../docs/reference/syntax.zh-CN.md)

</details>

## 运行与测试

[六库样式展示](css-gallery/README.md)提供独立运行的原生示例和 Chrome 视觉对照。

在仓库根目录运行。优先从 Rust 开始。对照脚本时复用同一个场景，显式选择 QuickJS 或 V8。

```sh
ruvue run examples/hello-world/Rust.rv --watch
ruvue test examples/events/Rust.rv --scenario examples/events/smoke.json
ruvue test examples/events/Events.rv --engine quickjs --scenario examples/events/smoke.json
```

| 任务 | Rust | 脚本对照 | 测试 |
|---|---|---|---|
| Pulse 音乐数据看板 | [App.rv](dashboard/App.rv) | Rust + daisyUI | [JSON](dashboard/test.json) |
| Forma Studio 矢量海报编辑器 | [App.rv](studio/App.rv) | Rust + Drawing | [JSON](studio/test.json) |
| Still 专注计时器 | [App.rv](focus/App.rv) | 纯 Rust | [JSON](focus/test.json) |
| 首次点击 | [Rust.rv](languages/Rust.rv) | [TypeScript.rv](languages/TypeScript.rv) | [JSON](languages/test.json) |
| 输入与重置 | [Rust.rv](hello-world/Rust.rv) | [App.rv](hello-world/App.rv) | [JSON](hello-world/smoke.json) |
| 开关和计算值 | [Rust.rv](counter/Rust.rv) | [Counter.rv](counter/Counter.rv) | [JSON](counter/smoke.json) |
| 两个输入框共享字段 | [Rust.rv](bindings/Rust.rv) | [Bindings.rv](bindings/Bindings.rv) | [JSON](bindings/smoke.json) |
| 子组件事件 | [Rust.rv](events/Rust.rv) | [Events.rv](events/Events.rv) | [JSON](events/smoke.json) |
| 组件插槽 | [Rust.rv](registry/Rust.rv) | [RegistryDemo.rv](registry/RegistryDemo.rv) | [JSON](registry/smoke.json) |
| 搜索与筛选 | [Rust.rv](people/Rust.rv) | [People.rv](people/People.rv) | [JSON](people/smoke.json) |
| 带键行重排 | [Rust.rv](layouts/Rust.rv) | [LayoutDemo.rv](layouts/LayoutDemo.rv) | [JSON](layouts/smoke.json) |
| 图片加载与错误 | [Rust.rv](images/Rust.rv) | [App.rv](images/App.rv) | [JSON](images/smoke.json) |

## 继续学习 Rust

[Counter](rust-counter/Counter.rv) · [Tags](rust-counter/Tags.rv) · [Tasks](rust-tasks/App.rv) · [Jobs](rust-jobs/App.rv) · [Cargo](rust-app) · [Workbench](rust-workbench)

## 专项示例

原有回归夹具保留对应脚本引擎。录制器覆盖计时器和 JS 导入，设置和排版验证脚本组件。原生桥接和外部帧示例需要相应生产者或平台环境。位图重挂示例只提交一帧，重新挂载后仍可显示该帧。

[Recorder](recorder/Recorder.rv) · [JS](recorder-js/Recorder.rv) · [Settings](settings/Settings.rv) · [Typography](typography) · [Bridge](native-bridge) · [Bitmap](bitmap) · [Surface](surface) · [位图重挂](bitmap-toggle) · [Packages](source-packages) · [CSS UI](../docs/compatibility/libraries.zh-CN.md)

[分发说明](../docs/licensing.zh-CN.md) · [MITNC-1.0](../LICENSE)
