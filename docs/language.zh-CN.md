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
- 在 setup 中使用 `provide('group', { model, select })`，后代用 `const group = inject('group', fallback)` 读取。字符串或 Symbol 键从最近的渲染祖先查找，包括插槽宿主。插槽表达式仍由声明方持有。引用和回调在脚本工作线程中保留原对象，读写 ref 使用 `.value`。显式提供的 `undefined` 会遮蔽默认值。用 `inject(key, factory, true)` 延迟创建默认值。带键重排保留上下文，在 `onUnmounted` 中注销注册项。见[上下文示例](../crates/ruvue-backend-ruvis/tests/fixtures/context/App.ruvue)。
- `useTemplateRef('counter')` 在组件挂载前及卸载后返回的引用值为 `null`。挂载后只读访问 `defineExpose` 公开的字段。单层带键列表提供按当前行序排列的只读数组，移除的实例不再可读。引用不提供原生句柄或 DOM。
- `aria-label` 与 `accessible-label` 映射到同一原生无障碍名称。只选一个。动态名称必须非空。此支持范围仅含名称。
- [绑定示例](../crates/ruvue-backend-ruvis/examples/Bindings.ruvue) · [场景测试](../crates/ruvue-backend-ruvis/examples/bindings.json) · [动态样式](css-scope.zh-CN.md)

## 属性和模型的边界

- `defineProps` 与 `withDefaults` 可使用自选的局部变量名。缺省的可选属性在脚本中为 `undefined`，布尔属性默认为 `false`，显式标量默认值优先。原生标量通道对缺省值使用空字符串、零或假。需要区分缺省和空值时，在脚本里计算显示值。
- 布尔属性使用裸 `disabled`、`:disabled="false"` 或字段绑定。静态字符串 `disabled="false"` 会报错。组件布尔属性遵循同一规则。
- 模型默认可省略，未绑定时使用组件本地状态。需要父级绑定时声明 `{ required: true }`。子级写入先更新共享值，再通知 `@update:modelValue` 或具名的 `@update:count`。原生编辑在提交后通知。父级直接赋值不会触发子级更新事件。
- `number` 映射为浮点。允许把 `ref(0)` 绑定到 `defineModel<number>()`。写回整数时只接受有符号 32 位整数，非法值在写入前抛出 TypeError。需要小数时使用 `ref<number>(0)`。
- `<template #icon>` 与 `<template v-slot:icon>` 支持多个子节点。暂不支持插槽参数。旧的 `slot="icon"` 仍可读取。
- 在导入的组件中，可在包裹元素上使用 `v-if="$slots.before"`，也可使用 `:class="{ leading: !!$slots.before, empty: !$slots.default }"`。每个调用点在投影前判断插槽是否传入。显式传入空模板算存在，只有回退内容算缺省。名称须与已声明的插槽出口一致。暂不支持调用插槽函数、动态名称和复合插槽表达式。
- [可运行示例](../crates/ruvue-backend-ruvis/examples/Contracts.ruvue) · [子组件](../crates/ruvue-backend-ruvis/examples/parts/Stepper.ruvue)

## 原生界面

窗口使用 `Window`，文本使用 `Text`。布局使用 `div` 和 CSS Flex 或 Grid。`<input>` 需要可写字符串模型和可访问名称。`<switch v-model="active">` 绑定布尔值。`<dialog v-model="open" width="320px" height="180px">` 绑定可写布尔值。脚本设置 `open.value` 控制显示，同一时间只能打开一个模态弹层。

非模态列表使用 `<dialog popover="auto" v-model="opened" width="100%" height="48px" @close="commit">`，紧跟同一容器内可聚焦的触发控件。弹层跟随触发器宽度，不参与文档流。绑定初值为 false 的可写布尔值。原生关闭时先回写 false，再调用可选的无参关闭处理函数。脚本主动关闭不触发该回调。同一时间仅支持一个弹层。

单行输入框的 `placeholder`、`readonly` 和 `aria-invalid` 支持字面量和绑定。占位符与实际值、剪贴板内容分离。只读状态仍可聚焦、选择和复制。Tab 和 Shift+Tab 进入单行输入框时选中已有文字，鼠标点击定位光标。组合框同样可声明 `aria-invalid`。

装饰性矢量图可使用[单条填充路径 SVG](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Vector.ruvue)。指定数值型 `viewBox`、静态 `path d`、`fill="currentColor"` 及 CSS 宽高。路径继承 CSS 颜色，外层控件应提供可访问名称。该子集不支持脚本、外部资源或任意 SVG 标记。

当前宿主为每组开关状态生成样式组合，单个窗口最多绑定四个不同的原生开关模型。普通组件私有布尔状态不占用这些位置。

从 `ruvue/timers` 按名导入 `setInterval`、`clearInterval`、`setTimeout`、`clearTimeout`。传入回调和正整数毫秒数，最大 2147483647。返回的编号仅在所属实例内用于取消。组件卸载自动取消任务。场景测试使用 `advanceMs` 推进时钟。

[Components](../crates/ruvue-backend-ruvis/examples/Components.ruvue) · [Instances](../crates/ruvue-backend-ruvis/examples/Instances.ruvue) · [Settings](../crates/ruvue-backend-ruvis/examples/Settings.ruvue) · [Recorder](../crates/ruvue-backend-ruvis/examples/Recorder.ruvue)

[Slint · 冻结参考](language-slint.zh-CN.md)

## 键盘与可访问状态

使用 `@keydown.arrow-down.prevent="next"` 或 `@keyup.home="reset"` 绑定无参处理器。支持方向键及 up、down、left、right 别名，home、end、page-up、page-down、enter、space、tab、escape、esc、backspace、delete。按键从焦点目标向祖先路由。匹配的 .prevent 在 UI 线程消费事件，阻止平台默认动作和继续冒泡，脚本按顺序异步执行。输入法预编辑期间按键交给编辑器。

使用 `<label for="read"><Text>允许读取</Text></label>` 关联具有 `id="read"` 的控件。标识符在挂载树内唯一。可用 `:for` 与 `:id` 绑定字符串。标签不参与 Tab 顺序，按下标签时目标获得焦点，在标签内释放才激活。目标控件仍需提供自己的可访问名称。

可点击且带标签的 div 支持 button、combobox、option、tab、checkbox、radio 和 switch。后三者使用布尔 `aria-checked`，checkbox 也接受 `mixed`。Space 抬起触发，Enter 无效。

组容器声明 `aria-label` 和 `role="tablist"` 或 `role="radiogroup"`。组内默认共享一个 Tab 停靠点。方向键跳过禁用项，首尾循环，标签页组内 Home 和 End 到达首尾可用项。左右方向跟随文字方向。标签页默认用左右键，设置 `aria-orientation="vertical"` 后用上下键。Enter 或 Space 激活焦点标签页，点击处理器更新 `aria-selected`。单选组移动时立即激活目标，组件维护互斥状态。用 `tabindex="-1"` 排除顺序入口并保留显式聚焦，`0` 允许顺序进入。见[组导航示例](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Groups.ruvue)。

带标签的 `progressbar` 支持有限数值 `aria-valuemin`、`aria-valuemax`（默认 0 和 100）、范围内的 `aria-valuenow` 和可选的 `aria-valuetext`。不确定进度时省略当前值。

combobox 使用布尔 aria-expanded 及字符串 aria-valuetext，option 使用布尔 aria-selected。可用冒号绑定。展开的单选控件显式监听 Tab 时，第一次 Tab 或 Shift+Tab 由关闭处理器接管，闭合后再按才移焦。组件负责提交高亮值并更新状态。见[按键用例](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Choice.ruvue)。编辑器根据 CSS color 绘制文字和插入光标，修改颜色时保留编辑历史。
