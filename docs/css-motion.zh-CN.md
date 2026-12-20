# CSS 动画与过渡

将状态留在组件，时长和中间帧交给 CSS。点一次按钮再于 80ms 反向，方块从 8px 返回，耗时 80ms。第二段可以替换第一段的脚本，模板和样式共用。

```html
<script lang="rust">
#[derive(Default)]
struct State { active: bool }
impl State {
    fn toggle(&mut self) { self.active = !self.active; }
}
</script>
<template>
  <window>
    <button @click="toggle">Toggle</button>
    <div class="tile" :class="{ on: active }" />
  </window>
</template>
<style>
.tile { width: 40px; height: 24px; background: #0055ff;
        translate: 0px; transition: translate 200ms linear; }
.tile.on { translate: 20px; }
@media (prefers-reduced-motion: reduce) {
  .tile { transition: none; }
}
</style>
```

```html
<script setup lang="ts">
const active = ref(false)
function toggle() { active.value = !active.value }
</script>
```

## 运行条件

默认从 crates.io 解析 Ruvis 0.2 系列，最低版本 0.2.2，要求 `motion-tracks = 1`。CLI 与 Cargo 构建助手默认启用完整轨道。联调本地渲染器时可显式传入 `--ruvis-path`。

```powershell
ruvue run examples/motion/App.rv --watch
ruvue render examples/motion/Tracks.rv --advance-ms 500 --output tracks.png
```

## 范围

- [App.rv](../examples/motion/App.rv) 演示旋转、多段淡入淡出和状态反转。`@keyframes` 接受 from、to、百分比和逗号列表。按属性分轨，缺省端点从底值取得。支持线性、常用 ease 曲线及 cubic-bezier。
- 支持 animation 和 transition 简写与长属性、延迟、有限或无限循环、方向、填充、暂停、多动画分层。列表后项覆盖同属性，过渡从当前样本继续。相同身份更新保留时间。隐藏或卸载时清理，重新挂载后重新开始。
- [Tracks.rv](../examples/motion/Tracks.rv) 和 [tracks.css](../examples/motion/tracks.css) 演示颜色、四边边框、多层外阴影、三色标渐变、尺寸、间距、路径运动及形变。布局使用显式长度或百分比。路径形变要求轮廓、闭合方式和三次段数相容。运动路径限单轮廓，显式设置 `offset-anchor: 0 0`，按百分比距离移动，可随切线转向。
- 仅二维变换。函数列表按书写顺序组合，插值要求对应项类型相容。复杂子树可能回退软件。CSS 背景图在相邻关键帧的缓动进度达到一半时切换，普通过渡跳过离散图像变化。动画透明度按合成层量化。启动前设置 `RUVUE_ANIMATED_OPACITY=native` 可对照原生舍入，静态透明度不受影响。见[验收记录](css-motion-plan.zh-CN.md)。

## 显式继承动画

动画默认不继承。`.child { animation: inherit; animation-duration: 4s; }` 先复制父元素的动画设置，再单独覆盖子元素时长。子元素运行自己的时间线，关键帧中的变量以子元素为准。只写 `animation-name: inherit` 不会复制时长。根元素无父级时使用初始值。

`initial` 和 `unset` 将相应动画属性恢复为初始值。`revert-layer` 回退当前层，`revert` 回退当前来源。全局关键字须独占声明值。未知关键帧名仍会报告诊断。
