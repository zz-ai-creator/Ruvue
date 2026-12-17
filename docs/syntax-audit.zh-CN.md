# Vue 3 与 CSS 语法审查

[English](syntax-audit.md) · [设计原则](design.zh-CN.md) · [当前语言规范](language.zh-CN.md)

下表保留实施前的审查结果。P0 至 P2 已在 Ruvis 路径实施，现行写法和限制见[语言规范](language.zh-CN.md)及 [CSS Lite](css-scope.zh-CN.md)。

## 优先对齐已有写法

| 优先级 | 实施前 | 调整建议与验收 |
| --- | --- | --- |
| P0 | `const props = defineProps<…>()` 可以编译。去掉等号两侧空格、将变量改名为 `options` 均失败。`withDefaults` 也固定使用 `props`。 | 从 AST 读取标识符和参数。分别测试格式变化以及脚本、模板内的局部别名。[脚本声明](https://vuejs.org/api/sfc-script-setup.html) |
| P0 | 父级使用 `slot="icon"` 投影内容。嵌套 `<template #icon>` 在分块时失败。 | 支持嵌套模板、`#icon` 和 `v-slot:icon`，保留子级 `<slot name="icon"/>`。验证回退内容、多个子节点、父级作用域与重复出口。作用域插槽参数另行评估。[插槽](https://vuejs.org/guide/components/slots.html) |
| P0 | 可选属性必须有默认值。无默认值的模型自动视为必填。默认模型名为 `modelValue`，写入使用共享绑定。 | 区分缺省值、默认值和显式 `required: true`。核对具名模型、事件顺序与 `update:modelValue` 契约，再判断兼容程度。[模型](https://vuejs.org/guide/components/v-model.html) |
| P0 | `number` 映射为浮点。`defineModel<number>()` 可绑定 `ref<number>(0)` 和 `ref(0.0)`，拒绝推断为整数的 `ref(0)`。 | 公开接口优先显式使用 `number`，需要整数约束时保留精确类型。先明确双向写回规则，再决定能否放宽类型。测试小数、边界和拒绝静默截断。 |
| P0 | `disabled="false"` 被解释为假。裸 `disabled` 失败。`:disabled="false"` 能通过。 | 现阶段推荐显式布尔绑定。分别规定原生布尔属性与组件 Boolean 属性的存在语义，迁移前对歧义字符串给出诊断。[组件属性](https://vuejs.org/guide/components/props.html) |
| P0 | `color-scheme: system` 跟随桌面。`light dark`、`dark light` 和 `normal` 均失败。 | 支持有顺序的配色列表。测完系统明暗偏好和局部覆盖再迁移 `system`，单独处理 `normal`。[CSS 配色调整](https://www.w3.org/TR/css-color-adjust-1/) |

## 补齐标准子集

| 优先级 | 实施前 | 调整建议与验收 |
| --- | --- | --- |
| P1 | `:class="{ active: active }"` 可用，对象简写和数组失败。动态样式接受带引号的 `'flex-grow'`，拒绝 `flexGrow`，目前只支持部分布局键。 | 统一处理 Vue 对象键，支持简写与数组。验证覆盖顺序、撤销和动态绘制属性。样式表仍使用 CSS 属性名。[类与样式](https://vuejs.org/guide/essentials/class-and-style.html) |
| P1 | 动态宽度的数值按逻辑像素处理。静态 `width: 12` 失败，`width: 0` 可用。 | 长度优先显式写单位。无单位属性继续使用数值。调整既有动态数值前先确定迁移办法。[CSS 值与单位](https://www.w3.org/TR/css-values-4/) |
| P1 | `@click="go"` 可用。`go()`、内联表达式、`v-on:`、`v-bind:` 和 `v-show` 失败。 | 完整指令与缩写共用绑定逻辑。表达式交给 JS 工作线程。分别验证 `v-show` 保留状态和 `v-if` 卸载实例。[模板表达式](https://vuejs.org/guide/essentials/template-syntax.html) · [事件](https://vuejs.org/guide/essentials/event-handling.html) |
| P1 | `accessible-label` 提供原生无障碍名称，`aria-label` 失败。 | 评估把 `aria-label` 映射到同一原生名称。验证动态名称和属性冲突，限定支持范围。[ARIA](https://www.w3.org/TR/wai-aria-1.2/) |
| P1 | `ref="editor"` 可在模板里直接读取 `defineExpose` 公开的 `editor.length`。 | 评估显式脚本引用，明确挂载、卸载和带键列表的引用生命周期。[模板引用](https://vuejs.org/guide/essentials/template-refs.html) |
| P2 | 简单变量回退可用。`flex: 1`、`rem`、`calc()`、命名颜色和 `rgb()` 失败。原生容器默认使用 Flex。 | 按控件需求补齐标准值。验证简写展开、变量继承和层叠优先级，明确原生默认布局。[Flexbox](https://www.w3.org/TR/css-flexbox-1/) · [变量](https://www.w3.org/TR/css-variables-1/) · [层叠](https://www.w3.org/TR/css-cascade-5/) |

## 保留原生约定

保留 `.ruvue`、`Window`、`Text`、`switch` 和布尔弹层模型。脚本保留 `.value`。`ref`、`computed` 和子组件的 `onUnmounted` 在 Ruvue 中自动可用，Vue 项目通常显式导入。保留显式导入的 `ruvue/timers`，在两种脚本引擎上验证卸载清理。[响应式](https://vuejs.org/api/reactivity-core.html) · [生命周期](https://vuejs.org/api/composition-api-lifecycle.html)

## 复核方法

每次只改一个条件，运行 `ruvue check App.ruvue --backend ruvis --json`。数值用例在子组件声明 `const count = defineModel<number>()`，父级导入后使用 `<Counter v-model="n"/>`，仅替换父级初始化表达式。CSS 用例将规则应用到实际渲染的 div。编译通过后，用 `tree`、`render` 和 QuickJS、V8 场景测试验证行为。实施时同步更新 CLI 能力、示例和诊断。

对应实现见[脚本解析](../crates/ruvue-compiler/src/setup.rs)、[组件宏](../crates/ruvue-compiler/src/setup/macros.rs)、[实例解析](../crates/ruvue-backend-ruvis/src/emit/components.rs)、[原生绑定](../crates/ruvue-backend-ruvis/src/emit/live.rs)和[样式编译](../crates/ruvue-backend-ruvis/src/style.rs)。
