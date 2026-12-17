# Slint · Ruvue 单文件组件语言规范草案

> 按 [M7 执行模型](m7.zh-CN.md) 静态编译 UI。用户脚本统一由工作线程上的 QuickJS 或 V8 执行。脚本默认使用 QuickJS，可通过 `--engine v8` 或 `runtime.engine` 切换。没有可执行脚本时生成纯原生应用。

[English](language-slint.md) · 简体中文

当前实现范围参见 [M2 原生响应式与事件](reactivity.zh-CN.md)。

当前可运行的静态组件语法见 [M1.4 本地组件](modules.zh-CN.md)。

[Slint → Ruvue 能力映射矩阵](specification/slint-capabilities.zh-CN.md) · [Slint 编译样例](specification/slint-probes.zh-CN.md)

本文区分三种状态。**已实现**表示本地 Rust 解析器具备该行为。**已定**表示后续编译器应遵守的设计约定。**提案**表示仍需验证的拼写或行为。本文中的组件示例展示目标语法，`ruvue-parser` 负责拆分外层块。本地静态编译器的支持范围见 [M1 说明](m1.zh-CN.md)。

## 1. 文件结构

**已实现**。默认使用 .ruvue，兼容 .vue 后缀。解析 API 接收字符串，不检查文件名。必须有且只有一个 `<template>`，可选一个 `<script>` 和一个 `<style>`，顺序自由。外层标签使用小写、成对闭合，块间只允许空白。解析器原样借用块正文和去除两端空白的属性文本，错误位置以 UTF-8 字节偏移表示。

当前解析器以第一个匹配的字面结束标签为界，即使它出现在字符串中。暂不支持嵌套 template 或外层自闭合块。分块成功不代表内部语法合法。

**已定**。脚本使用 setup 风格，允许省略脚本。样式优先使用 scoped。默认根元素为 Window，内建元素直接使用，标准控件自动按需导入。事件声明和组件别名属于提案。

```vue
<script setup lang="ts">
import { input, model, computed, event } from "ruvue"

const title = input("计数器")
const count = model(0)
const doubled = computed(() => count.value * 2)
const changed = event<int>()

function increment() {
  count.value++
  changed(count.value)
}
</script>

<template>
  <div class="counter">
    <Text>{{ title }}</Text>
    <Text class="result">两倍值 {{ doubled }}</Text>
    <Button @click="increment">增加</Button>
  </div>
</template>

<style scoped>
.counter {
  display: flex;
  flex-direction: column;
  padding: 16px;
  gap: 8px;
}

.result {
  color: var(--palette-foreground);
}
</style>
```

预期行为为初始两倍值 0，第一次点击后显示 2，父组件收到一次参数为 1 的 changed 回调。若父组件先将 count 设置为 3，显示值应随之变为 6。此时没有执行 increment，不应额外触发手写的 changed 回调。

## 2. 属性、权限和引用

**已定**。以下五个声明以组件为作用域。内部指声明该属性的组件，外部指调用它的父组件或宿主。写权限指声明完成后的赋值权限。

| 声明 | Slint 目标 | 内部 | 外部 |
| --- | --- | --- | --- |
| `input("标题")` | in property | 只读 | 读写 |
| `output(false)` | out property | 读写 | 只读 |
| `model(0)` | in-out property | 读写 | 读写 |
| `ref(false)` | private property 或脚本私有状态 | 读写 | 不可见 |
| `computed(() => count.value * 2)` | 私有表达式绑定或脚本计算 | 只读 | 默认不可见 |

脚本中 `const` 固定引用本身。属性声明决定 `.value` 能否写入。TypeScript 的 readonly 可以辅助类型检查，但无法独自描述属性方向。JS 和 TS 都必须遵守相同的访问权限。

```ts
const title = input("标题")
const ready = output(false)
const count = model(0)
const loading = ref(false)
const doubled = computed(() => count.value * 2)

count.value++                   // 读取并写回
loading.value = true            // 私有状态
ready.value = !loading.value    // 外部只能读取 ready
observe(count)                  // 传递引用
renderNumber(count.value)       // 传递调用时的数值
```

下列写法应报告错误。模板自动解包规则不得用于修复脚本里的遗漏。

```ts
title.value = "新标题"  // 输入属性在组件内部只读
doubled.value = 10     // 计算属性只读
count++                // 数值操作需要 count.value
count = ref(1)         // const 引用不可替换
```

**类型规则**。原生子集已支持[字面量推断与显式泛型](reactivity.zh-CN.md#类型与依赖)，例如 `input<string>("")`。JS 的 number 不能一概映射成 Slint int。精度、范围、溢出和单位转换需要单独验证。下例 int 和 float 已实现，length 和 color 泛型仍为提案。

```ts
const count = model<int>(0)
const progress = model<float>(0)
const width = input<length>("100px")
const accent = input<color>("#0078d4")
```

## 3. 模板和事件

**已定**。模板内的插值和普通属性绑定对顶层响应式引用自动取值，写作 `{{ count }}` 和 `:value="count"`。双向绑定保留可写目标，事件绑定保留函数。脚本中的 `count` 始终表示引用。对嵌套对象、数组元素和函数参数暂不承诺递归解包。

| 写法 | 对应能力和限制 |
| --- | --- |
| `<div>` | 按布局和样式生成布局容器或 Rectangle，无 HTML 默认样式 |
| `<Text>{{ title }}</Text>` | 将文本内容绑定到组件的 text 属性 |
| `:enabled="ready"` | 按目标属性类型检查绑定表达式 |
| `@click="increment"` | 由组件适配表映射到原生回调 |
| `v-model` | 双向绑定，源必须可写，目标必须有对应的双向接口 |
| `v-if` | 对应 Slint 条件实例化 |
| `v-for` | 对应 Slint 重复实例化，当前支持字符串数组、固定字段对象数组和可选索引，键和复用规则待定 |

**M2 已实现无参、单参数和多参数组件事件**，详见 [原生响应式与事件](reactivity.zh-CN.md)。用 `event()` 或 `event<T>()` 声明对外回调，调用时检查参数。组件接口由适配表明确声明，不按名称猜测。父组件绑定示例为 `<Counter v-model:count="hours" @changed="onChanged" />`。默认模型名为 modelValue，多模型按属性名分别绑定。

## 4. CSS Lite

**已定**。静态样式在构建期匹配，主题变量和动态值保留原生绑定。以组件内的单类选择器为起点，同等优先级按声明顺序覆盖。样式必须符合目标组件公开的属性接口。不要绕过控件的主题、状态和交互约束。

| CSS Lite 候选写法 | Slint 目标或适用条件 |
| --- | --- |
| `display: flex` | 默认单行 HorizontalLayout。显式换行生成 FlexboxLayout，详见 [M1 CSS Lite](css-lite.zh-CN.md) |
| display: grid | GridLayout，显式行列从 1 开始，可跨格 |
| color-scheme、var(--palette-foreground) | 标准 Palette 主题和属性绑定 |
| `flex-direction: column` | 配合 flex 生成 VerticalLayout |
| `gap`、`padding` | 布局的 spacing、padding |
| `width`、`height`、最小和最大尺寸 | 对应尺寸约束，单位须适用于目标 |
| `background`、`border-radius`、`opacity` | 目标元素公开的视觉属性 |
| `color`、`font-size`、`text-align` | 文本属性，通过组件适配表转换 |

开头示例中的容器应生成以下布局骨架。内容由组件适配层填入。

```slint
VerticalLayout {
    padding: 16px;
    spacing: 8px;
    // Text、Text、Button
}
```

**提案**。保留 Slint 原生的 horizontal-stretch 和 vertical-stretch。评估用 `:state(active)` 表达原生状态，用 transition 表达属性动画。只有在触发时机和插值行为明确时才开放。不能将 flex-grow 无条件等同于原生 stretch。

不承诺浏览器盒模型、完整层叠继承、文档流、DOM API 或 v-html。未支持的选择器、属性、单位和组合必须报错。

## 5. 诊断与原生扩展

**已定**。诊断应指出 .ruvue 原始文件、行列、出错表达式和原因。生成文件中的内部坐标不能代替源文件位置。示例诊断如下，错误编号待定。

```text
Counter.ruvue:8:3  输入属性 title 在组件内部只读
  title.value = "新标题"
  若需要父子双向修改，请声明为 model()。

Panel.ruvue:14:3  CSS Lite 当前无法映射 backdrop-filter
  backdrop-filter: blur(20px);
  请移除此声明或改用后端支持的背景样式。
```

**提案**。保留 `<template lang="slint">` 和直接导入 .slint 组件的路径。原生模板中的表达式遵循 Slint 语义，外层接口仍须检查类型和权限。原生模板与 CSS Lite 混用、具名插槽、watch、异步调度和跨组件生命周期尚待单独设计。
