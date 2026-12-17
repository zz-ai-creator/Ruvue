# M1.4 本地组件

> 此页记录冻结的 Slint 后端。当前规范见 [Ruvue 语言与组件](language.zh-CN.md)

[English](modules.md) · 简体中文

[设置窗口](../examples/settings/Settings.ruvue) 使用一个入口和四个可复用组件。运行以下命令查看原生界面或生成的 Slint。

```sh
cargo run --locked --bin ruvue -- run examples/settings/Settings.ruvue
cargo run --locked --bin ruvue -- emit examples/settings/Settings.ruvue --target slint
```

## 调用和声明

以下入口使用示例中的 Section 和 OptionRow。

```vue
<script setup>
import Section from './components/Section.ruvue'
import OptionRow from './components/OptionRow.ruvue'
</script>
<template>
  <Window>
    <Section heading="编辑器">
      <OptionRow caption="自动保存" note="离开窗口时保存" enabled="true" />
    </Section>
  </Window>
</template>
```

OptionRow 在自己的目录内导入 Description。文件内的组件名对其他文件不可见。

```vue
<script setup>
import Description from './Description.ruvue'
defineProps({ caption: String, note: String, enabled: Boolean })
</script>
<template>
  <HorizontalLayout>
    <Description :title="caption" :detail="note" />
    <Switch :checked="enabled" />
  </HorizontalLayout>
</template>
```

也可以使用 `<script setup lang="ts">` 和 `const props = defineProps<{ title: string; detail: string }>()`。文本节点支持单个完整插值，例如 `{{ props.title }}`。属性绑定只接受声明过的名称或 props.名称。编译器检查源属性与目标输入类型。

## 编译规则

- 入口以 Window 为根。子组件以一个非窗口元素为根。每个文件单独编译 scoped 样式，插槽内容使用调用方样式。
- 仅支持 ./ 或 ../ 开头、含 .ruvue 或 .vue 扩展名的默认导入。组件别名以大写字母开头，仅用 ASCII 字母和数字，不可与已注册组件同名。路径按引用文件所在目录解析。规范化路径相同的组件只生成一次。循环导入和超过 64 层的导入链会报告错误。
- 子组件的 defineProps 只可声明一次。所有属性必填。String、Boolean、Number 对应 Slint string、bool、float。TS 形式可显式写 int、float。静态值使用带引号的属性，布尔值为 true 或 false。class 用于调用位置的样式，不能声明为 prop。
- 单个空的默认 `<slot />` 生成 Slint `@children`。没有插槽的组件不接收嵌套内容。文本需包在 Text 等元素中。
- 上述示例保留 M1.4 的单向属性写法。当前设置窗口已升级为 [M2 原生响应式与事件](reactivity.zh-CN.md)，使用 model 和 v-model 跨组件回写状态。
