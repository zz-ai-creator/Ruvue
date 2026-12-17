# 原生 UI 契约

> 此页记录冻结的 Slint 后端。当前规范见 [Ruvue 语言与组件](language.zh-CN.md)

> 本文记录早期版本的行为。脚本执行、回调与引擎选择以 [M7](m7.zh-CN.md) 为准。

[English](native-ui.md) · 简体中文

[Recorder](../examples/recorder/Recorder.ruvue) 演示会话计时、动画、菜单和弹窗。[Confirm](../examples/recorder/Confirm.ruvue) 是独立对话框。示例仅验证界面行为，计数值表示定时回调次数。录音采集和精确计时由宿主负责。

## 创建和变更通知

```vue
<script setup>
const running = model(false)
const ticks = output(-1)
const changes = output(0)
function reset() { ticks.value = 0 }
function count() { ticks.value++ }
function notify() { changes.value++ }
function toggle() { running.value = !running.value }
</script>
<template>
  <Window @init="reset" @changed-running="notify">
    <Timer interval="1s" :running="running" @triggered="count"/>
    <Button @click="toggle">{{ ticks }}</Button>
  </Window>
</template>
```

根元素接受 @init 和 @changed-NAME，后者对应已声明的属性。初始化在组件创建时执行，初始主题和用户逻辑共享同一 init 块。Slint 调度变更通知，同值写入或同一批次内改动后恢复原值可能不触发通知。原生控件的 @changed 仍使用其自身回调签名。

Timer 是 Slint 非可视元素。可以绑定 running，也可使用无条件模板 ref，通过 `@click="clock.restart()"` 调用 start、stop、restart 等原生方法。显式写入可能替换原绑定，建议统一控制来源。组件销毁会释放计时器，仅隐藏窗口时组件可能仍然存活。

## 视觉效果

```css
.badge {
    background: linear-gradient(90deg, #103457 0%, #217b81 100%);
    box-shadow: 0px 3px 6px #10203044;
    transform-origin: 100px 24px;
    transform: rotate(0deg) scale(1);
    opacity: 0.6;
    transition: opacity 180ms ease-in-out, transform-scale 200ms ease;
}
.active { opacity: 1; transform: rotate(1deg) scale(1.02); }
```

将 `class="badge"` 和 `:class="{ active: running }"` 组合。条件类改变属性绑定，基础类上的 transition 生成 Slint animate 块。进入和退出共用时长与缓动，中途切换由 Slint 处理。不同的进入退出规则及具名状态可通过 [--lib](component-registry.zh-CN.md) 注册原生组件。

线性渐变使用角度，径向渐变使用 circle。至少两个颜色，可选位置按百分比递增或相等。阴影依次指定两个偏移量、非负模糊半径和颜色。变换原点使用 px。旋转与统一缩放按 Slint 固定顺序组合。布局外通过 x、y 定位。可过渡属性包括透明度、尺寸、位置、颜色、背景、圆角、旋转和缩放，具体受目标接口限制。时间单位为 ms 或 s，缓动支持 linear、ease、ease-in、ease-out、ease-in-out。

## 组件和资源

- 通过 --lib 注册 .slint 文件的公开导出。原生代码保留独立文件和 Slint 类型检查。当前不开放内联原生模板块。
- `v-tr-text="Save"` 为可写字符串属性生成 @tr。`v-tr-title="Recorder | Details"` 增加上下文。`v-tr-text="Recorder | {n} second | {n} seconds | ticks"` 增加复数形式和 int 绑定。竖线分隔各段。应用负责翻译目录和语言选择。
- Flickable 用 content-height 和 content-width 表达内容尺寸，视口尺寸单独指定。标准库仍可使用 ScrollView。
- Dialog 可作为应用根元素。StandardButton 使用原生 kind 和 @clicked。模态关系和关闭由宿主决定。
- PopupWindow 使用无条件 ref，通过 `@click="info.show()"` 或 `@click="info.close()"` 控制。定位、关闭策略和焦点由 Slint 管理。
- ContextMenuArea 包含 Menu 和交互内容。MenuItem 支持 title、enabled 和 @activated，子菜单使用嵌套 Menu。

## 同步动作

```ts
function next(n: int): int { return Math.max(n + 1, 0) }
function tick() {
    const value = next(ticks.value)
    if (running.value) { ticks.value = value } else { ticks.value = 0 }
}
```

支持只读标量局部变量和带花括号的条件语句。else 与前一个右花括号写在同一行。带结果类型的私有函数以 return 结束，可调用之前声明的有类型函数。需要标量返回值的原生回调须严格匹配签名并同步返回。组件 event 声明仍为无返回值事件。

纯绑定支持 Slint Math.abs、Math.min、Math.max、Math.round、Math.ceil 和 Math.floor。min 和 max 接收两个类型兼容的数值。舍入运算产生整数，精度和舍入遵循 Slint。任意函数调用、递归、异常和异步执行不在静态语法范围内。

参见[编译器用例](../crates/ruvue-backend-slint/tests/p2.rs)、[原生交互用例](../crates/ruvue-backend-slint/tests/native-p1/probe.rs)与[验收说明](workspace.zh-CN.md)。
