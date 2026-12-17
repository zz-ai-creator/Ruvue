# Ruvue 语言与组件

[English](language.md) · 简体中文

使用 `.ruvue` 或 `.vue`，通过相对路径默认导入组件。模板和 CSS Lite 静态编译。脚本由 QuickJS 或 V8 执行。以下是供父组件导入的编辑器。

```vue
<script setup lang="ts">
const props = withDefaults(defineProps<{ label: string; locked?: boolean }>(), { locked: false })
const value = defineModel<string>({ required: true })
const length = computed<int>(() => value.value.length)
defineExpose({ length })
const emit = defineEmits<{ clear: [previous: string] }>()
function clear() {
  const previous = value.value
  value.value = ""
  emit("clear", previous)
}
</script>
<template>
  <div class="field">
    <input v-model="value" :disabled="locked" :accessible-label="label"/>
    <div @click="clear" :disabled="locked"><slot><Text>Clear</Text></slot></div>
  </div>
</template>
<style scoped>
.field { display: flex; gap: 8px; }
</style>
```

## 组件契约

- `defineProps` 声明只读属性，脚本读 `props.label`，模板直接使用 `label`。可选属性可以省略默认值。
- `ref` 创建私有状态，`computed<T>` 创建只读派生值。脚本显式使用 `.value`。当前组件边界支持 string、boolean、number、int 和 float。
- `defineModel<T>()` 对应父级 `v-model`。具名模型使用 `const count = defineModel<int>('count', { default: 0 })` 和 `v-model:count`。父级提供类型兼容的可写字段。
- `defineEmits` 声明事件参数元组，父级用 `@clear="onClear"` 接收。父级通过 `ref="editor"` 和 `{{ editor.length }}` 读取显式公开的值。公开值不能用作模型。
- `<slot/>` 和 `<slot name="icon"/>` 支持回退内容。父级用 `<template #icon>` 投影内容，保留父级绑定和样式作用域。主题变量、字体、语言元数据和排版方向沿视图树继承，可局部覆盖。
- 使用单层带行键的 `v-for`。重排保留实例，删除行或关闭 `v-if` 时调用 `onUnmounted`。

## 模板绑定和组件引用

`v-bind:prop` 与 `:prop` 等价，`v-on:click` 与 `@click` 等价。模板直接写字段名，脚本用 `.value`。插值、条件、动态标签和样式支持单个 JS 表达式。编译器解析表达式并生成工作线程上的派生值和事件函数。调用、赋值和自增可用于事件，绑定中禁止赋值和自增。组件事件的第一个参数可用 `$event` 读取。原生点击不提供 DOM 事件对象。闭包、多条语句和依赖行变量的复杂计算放在脚本中。行模板可直接绑定 `row.field`。

```vue
<script setup>
import CountButton from './parts/CountButton.ruvue'
const visible = ref(true)
const counter = useTemplateRef('counter')
const report = computed<string>(() => 'Count ' + (counter.value?.count ?? 0))
</script>
<template>
  <Window>
    <div v-on:click="visible = !visible" aria-label="Toggle"><Text>Toggle</Text></div>
    <CountButton ref="counter" v-show="visible" label="Local"/>
    <Text>{{ report }}</Text>
  </Window>
</template>
```

- `v-show` 隐藏视图并保留实例、状态和计时任务。`v-if` 卸载实例。不可把 `v-show` 用在窗口或弹层根上。
- `useTemplateRef('counter')` 在组件挂载前及卸载后返回的引用值为 `null`。挂载后只读访问 `defineExpose` 公开的字段。单层带键列表提供按当前行序排列的只读数组，移除的实例不再可读。引用不提供原生句柄或 DOM。
- `aria-label` 与 `accessible-label` 映射到同一原生无障碍名称。只选一个。动态名称必须非空。此支持范围仅含名称。
- [绑定示例](../crates/ruvue-backend-ruvis/examples/Bindings.ruvue) · [场景测试](../crates/ruvue-backend-ruvis/examples/bindings.json) · [动态样式](css-scope.zh-CN.md)

## 属性和模型的边界

- `defineProps` 与 `withDefaults` 可使用自选的局部变量名。缺省的可选属性在脚本中为 `undefined`，布尔属性默认为 `false`，显式标量默认值优先。原生标量通道对缺省值使用空字符串、零或假。需要区分缺省和空值时，在脚本里计算显示值。
- 布尔属性使用裸 `disabled`、`:disabled="false"` 或字段绑定。静态字符串 `disabled="false"` 会报错。组件布尔属性遵循同一规则。
- 模型默认可省略，未绑定时使用组件本地状态。需要父级绑定时声明 `{ required: true }`。子级写入先更新共享值，再通知 `@update:modelValue` 或具名的 `@update:count`。原生编辑在提交后通知。父级直接赋值不会触发子级更新事件。
- `number` 映射为浮点。允许把 `ref(0)` 绑定到 `defineModel<number>()`。写回整数时只接受有符号 32 位整数，非法值在写入前抛出 TypeError。需要小数时使用 `ref<number>(0)`。
- `<template #icon>` 与 `<template v-slot:icon>` 支持多个子节点。暂不支持插槽参数。旧的 `slot="icon"` 仍可读取。
- [可运行示例](../crates/ruvue-backend-ruvis/examples/Contracts.ruvue) · [子组件](../crates/ruvue-backend-ruvis/examples/parts/Stepper.ruvue)

## 原生界面

窗口使用 `Window`，文本使用 `Text`。布局使用 `div` 和 CSS Flex 或 Grid。`<input>` 需要可写字符串模型和可访问名称。`<switch v-model="active">` 绑定布尔值。`<dialog v-model="open" width="320px" height="180px">` 绑定可写布尔值。脚本设置 `open.value` 控制显示，同一时间只能打开一个模态弹层。

当前宿主为每组开关状态生成样式组合，单个窗口最多绑定四个不同的原生开关模型。普通组件私有布尔状态不占用这些位置。

从 `ruvue/timers` 按名导入 `setInterval`、`clearInterval`、`setTimeout`、`clearTimeout`。传入回调和正整数毫秒数，最大 2147483647。返回的编号仅在所属实例内用于取消。组件卸载自动取消任务。场景测试使用 `advanceMs` 推进时钟。

[Components](../crates/ruvue-backend-ruvis/examples/Components.ruvue) · [Instances](../crates/ruvue-backend-ruvis/examples/Instances.ruvue) · [Settings](../crates/ruvue-backend-ruvis/examples/Settings.ruvue) · [Recorder](../crates/ruvue-backend-ruvis/examples/Recorder.ruvue)

[Slint · 冻结参考](language-slint.zh-CN.md)
