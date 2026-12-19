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

完整轨道需要带 `motion-tracks = 1` 能力的 Ruvis 和 ui 特性。目前用本地 0.2.2 候选和 ruvis-gles 0.2.1 候选联验。默认注册表 0.2.1 仍使用旧循环与过渡。请使用本分支构建的 CLI 和匹配渲染器。Cargo 项目需同时覆盖两个包的路径，在 prepare 和 build 时设置 `RUVUE_MOTION_TRACKS=1`。

```powershell
$env:RUVIS_PATH = (Resolve-Path ../Ruvis/crates/ruvis).Path
ruvue run examples/motion/App.rv --watch
ruvue render examples/motion/Tracks.rv --advance-ms 500 --output tracks.png
```

## 范围

- [App.rv](../examples/motion/App.rv) 演示旋转、多段淡入淡出和状态反转。`@keyframes` 接受 from、to、百分比和逗号列表。按属性分轨，缺省端点从底值取得。支持线性、常用 ease 曲线及 cubic-bezier。
- 支持 animation 和 transition 简写与长属性、延迟、有限或无限循环、方向、填充、暂停、多动画分层。列表后项覆盖同属性，过渡从当前样本继续。相同身份更新保留时间。隐藏或卸载时清理，重新挂载后重新开始。
- [Tracks.rv](../examples/motion/Tracks.rv) 和 [tracks.css](../examples/motion/tracks.css) 演示颜色、四边边框、多层外阴影、三色标渐变、尺寸、间距、路径运动及形变。布局使用显式长度或百分比。路径形变要求轮廓、闭合方式和三次段数相容。运动路径限单轮廓，显式设置 `offset-anchor: 0 0`，按百分比距离移动，可随切线转向。
- 仅二维变换。函数列表按书写顺序组合，插值要求对应项类型相容。复杂子树可能回退软件。渐变连续插值与 Chrome 的离散切换有差异，路径抗锯齿、分数平移和部分混色也未逐像素一致。见[验收记录](css-motion-plan.zh-CN.md)。
