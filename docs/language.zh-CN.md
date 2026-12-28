# Ruvue 语言与组件

新组件使用 `.rv`，兼容 `.vue` 与旧版 `.ruvue`。参阅[原生 Rust 视图、组件与热更新](native-views.zh-CN.md)，或运行 `ruvue run examples/rust-tasks/App.rv --watch`。

[English](language.md) · 简体中文 · [元素语义](reference/elements.zh-CN.md)

[事件接口](reference/events.zh-CN.md) · [Rust 视图](native-views.zh-CN.md) · [宿主 API](guide/script-host.zh-CN.md)

## 组件语法

从相同的计数器开始。以下两个完整组件共用一份[操作测试](../examples/languages/test.json)。更多模型、属性和事件写法见 [Rust 与 TS 语法对照](reference/syntax.zh-CN.md)。

### Rust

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

### TypeScript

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

## TypeScript 组件接口详解

组件使用 .rv 或 .vue 文件。库、组件、脚本和样式共用[统一资源解析](stylesheets.zh-CN.md#统一资源解析)。模板和 CSS Lite 静态编译。TS/JS 脚本由 QuickJS 或 V8 执行。以下是供父组件导入的编辑器。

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
    <div @click="clear" :disabled="locked"><slot><text>Clear</text></slot></div>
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
- JS/TS 模板使用单层带行键的 `v-for`。[原生 Rust 视图](native-views.zh-CN.md) 还支持嵌套循环。重排保留实例，删除行或关闭 `v-if` 时调用 `onUnmounted`。

### 组件事件与原生事件同名时

子组件声明了 `select` 和 `click` 后，父级的监听只接收组件发出的参数。子组件内按钮的原生点击不会再次调用这些监听。

```vue
<Emitter @select="both" @select.once="first($event)" v-on:click="first($event)" />
```

子组件发出 `select(42, true)` 时，`both` 收到两个参数，`first` 只收到 42。再次发出时只调用 `both`。每个组件实例独立记录已经调用的 `.once` 监听，`v-if` 卸载后重新挂载会重新注册。Rust 方法引用须匹配完整参数元组。若要忽略全部参数，显式写 `reset()`。JS 的 `defineEmits(['select'])` 只声明名称，TS 的 `defineEmits<{ select: [] }>()` 则要求零个参数。

对照示例提供 [Rust](../tools/events/ComponentOnce.rv)、[TS](../tools/events/ComponentOnceTS.rv) 和 [JS](../tools/events/ComponentOnceJS.rv) 三种写法。

## 模板绑定和组件引用

`v-bind:prop` 与 `:prop` 等价，`v-on:click` 与 `@click` 等价。模板直接写字段名，脚本用 `.value`。插值、条件、动态标签和样式支持单个 JS 表达式。编译器解析表达式并生成工作线程上的派生值和事件函数。调用、赋值和自增可用于事件，绑定中禁止赋值和自增。组件事件的第一个参数可用 `$event` 读取。原生点击不提供 DOM 事件对象。闭包、多条语句和依赖行变量的复杂计算放在脚本中。行模板可直接绑定 `row.field`。

```vue
<script setup>
import CountButton from './parts/CountButton.rv'
const visible = ref(true)
const counter = useTemplateRef('counter')
const report = computed<string>(() => 'Count ' + (counter.value?.count ?? 0))
</script>
<template>
  <window>
    <div v-on:click="visible = !visible" aria-label="Toggle"><text>Toggle</text></div>
    <CountButton ref="counter" v-show="visible" label="Local"/>
    <text>{{ report }}</text>
  </window>
</template>
```

- `v-show` 隐藏视图并保留实例、状态和计时任务。`v-if` 卸载实例。不可把 `v-show` 用在窗口或弹层根上。
- 在 setup 中使用 `provide('group', { model, select })`，后代用 `const group = inject('group', fallback)` 读取。字符串或 Symbol 键从最近的渲染祖先查找，包括插槽宿主。插槽表达式仍由声明方持有。引用和回调在脚本工作线程中保留原对象，读写 ref 使用 `.value`。显式提供的 `undefined` 会遮蔽默认值。用 `inject(key, factory, true)` 延迟创建默认值。带键重排保留上下文，在 `onUnmounted` 中注销注册项。见[上下文示例](../crates/ruvue-backend-ruvis/tests/fixtures/context/App.rv)。
- `useTemplateRef('counter')` 在组件挂载前及卸载后返回的引用值为 `null`。挂载后只读访问 `defineExpose` 公开的字段。单层带键列表提供按当前行序排列的只读数组，移除的实例不再可读。引用不提供原生句柄或 DOM。
- `aria-label` 与 `accessible-label` 映射到同一原生无障碍名称。只选一个。动态名称必须非空。此支持范围仅含名称。
- [绑定示例](../crates/ruvue-backend-ruvis/examples/Bindings.rv) · [场景测试](../crates/ruvue-backend-ruvis/examples/bindings.json) · [动态样式](css-scope.zh-CN.md)

## 属性和模型的边界

- `defineProps` 与 `withDefaults` 可使用自选的局部变量名。缺省的可选属性在脚本中为 `undefined`，布尔属性默认为 `false`，显式标量默认值优先。可选布尔属性可用 `withDefaults(defineProps<{ disabled?: boolean }>(), { disabled: undefined })` 保留缺省值。脚本中用 `props.disabled ?? inherited` 即可保留显式传入的 `false`。原生标量通道对缺省值使用空字符串、零或假。需要区分缺省和空值时，在脚本里计算显示值。
- 布尔属性使用裸 `disabled`、`:disabled="false"` 或字段绑定。静态字符串 `disabled="false"` 会报错。组件布尔属性遵循同一规则。
- 模型默认可省略，未绑定时使用组件本地状态。要求父级提供值时声明 `{ required: true }`。使用 `v-model` 时，子级写入先更新共享值，再通知 `@update:modelValue` 或具名的 `@update:count`。原生编辑在提交后通知。父级直接赋值不会触发子级更新事件。
- `number` 映射为浮点。允许把 `ref(0)` 绑定到 `defineModel<number>()`。写回整数时只接受有符号 32 位整数，非法值在写入前抛出 TypeError。需要小数时使用 `ref<number>(0)`。
- `<template #icon>` 与 `<template v-slot:icon>` 支持多个子节点。暂不支持插槽参数。旧的 `slot="icon"` 仍可读取。
- 在导入的组件中，可在包裹元素上使用 `v-if="$slots.before"`，也可使用 `:class="{ leading: !!$slots.before, empty: !$slots.default }"`。每个调用点在投影前判断插槽是否传入。显式传入空模板算存在，只有回退内容算缺省。名称须与已声明的插槽出口一致。在 `v-if` 和对象形式的 `:class` 中，可用同一种运算符 `||` 或 `&&` 串联多个插槽判断，最多包含一个动态布尔字段或真值判断，例如 `v-if="!!label || !!$slots.default || !$slots.icon"`。暂不支持混用运算符、调用插槽函数或动态名称。按钮绑定的 `aria-label` 为空时，从内容中提取名称，包括嵌套插槽文字，并排除 `aria-hidden` 子树。仍无名称时会报错。
- [可运行示例](../crates/ruvue-backend-ruvis/examples/Contracts.rv) · [子组件](../crates/ruvue-backend-ruvis/examples/parts/Stepper.rv)

### 受控状态和本地状态

子组件声明 `const keys = defineModel<string[]>("checkedItems", { default: [] })` 后，可以选择下列一种绑定方式。

| 绑定方式 | 给 `keys.value` 赋新数组时的行为 |
|---|---|
| `<Pick/>` | 组件实例自行维护选中项。 |
| `<Pick :checkedItems="initial"/>` | 子级以传入数组为初值，本地替换一直有效，直到父级提供另一个数组。 |
| `<Pick :checkedItems="selection" @update:checkedItems="decide"/>` | 子级提出新选中项，父级处理函数决定接受、转换或维持原值。此处也可使用只读计算属性。 |
| `<Pick v-model:checkedItems="selection"/>` | 子级直接写入父级的可写字段。 |

默认模型使用 `:modelValue` 和 `@update:modelValue`。每个模型只提供一次值。更新时替换整个数组，避免原地修改共享数组。参见[受控模型示例](../crates/ruvue-backend-ruvis/tests/fixtures/controlled/App.rv)。

组件内的 `defineModel()` 提供只读属性 `isBound`。父级提供双向绑定或传入模型值时为真，包括只传初值且未监听更新的情形。该属性无法判断父级是否接受更新。

内联计算函数如 `computed<string[]>((previous = []) => [...previous, String(props.step)])` 可以读取上一次成功求值的结果。首次参数为 `undefined`。每个挂载实例独立保存结果，依赖不变时重复读取复用结果。请保持计算函数无副作用，将前值视为只读，更新时替换数组。仅实际求值的结果会被保留。参见[前值示例](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Previous.rv)。

### 根节点属性与事件监听器

优先匹配已声明的属性和模型。其余受支持的原生属性透传到唯一的渲染根节点，包括 `id`、`for`、`role`、`tabindex`、无障碍属性、`disabled`、`required`、`readonly`、`placeholder`、`lang` 和 `dir`。外部标量属性覆盖根节点同名属性。类名合并。多层动态样式绑定应使用不同的键。最终元素仍须符合原生校验规则。暂不支持任意属性和 `$attrs` 对象。

已声明的组件事件只消费一次监听器。其余原生点击和带按键过滤的监听器在根节点上由内向外依次执行。同一按键的任一监听器声明 `.prevent` 即保留该修饰符。它影响原生默认行为及向祖先路由，同一根节点的两个处理函数仍会执行。

在 setup 中使用 `const id = useId()`，每次挂载时生成一个字符串。脚本和模板中直接使用，例如 `:id="id + '-hint'"`。同一脚本工作线程内每次调用都会分配新 ID。带键实例重排时保留 ID，重新挂载会分配新 ID。手写 ID 应避免与生成值重复。

## 原生界面

窗口使用 `window`，文本使用 `text`。布局使用 `div` 和 CSS Flex 或 Grid。输入控件需要可访问名称。文本输入框绑定字符串。监听开关的原生变更使用 `<input type="checkbox" role="switch" aria-label="提醒" v-model="active" @change="changed"/>`。监听器收到 Event，确认目标为复选框后读取 `event.target.checked`。受控组件可另行发送本次请求的布尔值。程序直接修改模型不会触发 change。`<dialog v-model="open" width="320px" height="180px">` 绑定可写布尔值。脚本设置 `open.value` 控制显示，同一时间只能打开一个模态弹层。

非模态列表使用 `<dialog popover="auto" v-model="opened" width="100%" height="48px" @close="commit">`，紧跟同一容器内可聚焦的触发控件。弹层跟随触发器宽度，不参与文档流。绑定初值为 false 的可写布尔值。原生关闭时先回写 false，再调用可选的无参关闭处理函数。脚本主动关闭不触发该回调。同一时间仅支持一个弹层。

使用 `defineProps<{ options: { value: string; label: string; ariaLabel?: string }[] }>()` 声明扁平记录数组。字段只接受标量，列表用 `v-for="item in options" :key="item.value"` 指定稳定且唯一的键。可用计算数组派生 `name: item.ariaLabel || item.label` 等字段。更新选项时替换整个数组。锚定弹层支持 `:height="height"`，打开时高度必须是有限正数，单位为逻辑像素。参见[列表选择示例](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/RecordPicker.rv)。

单行输入框的 `placeholder`、`readonly` 和 `aria-invalid` 支持字面量和绑定。占位符与实际值、剪贴板内容分离。只读状态仍可聚焦、选择和复制。Tab 和 Shift+Tab 进入单行输入框时选中已有文字，鼠标点击定位光标。

输入框可使用 `required` 或 `:required="mandatory"`。原生输入框以及 `combobox`、`checkbox`、`radio`、`radiogroup` 角色支持布尔属性 `aria-required` 和 `aria-invalid`。原生或 ARIA 必填属性任一为真时，字段标记为必填。应用负责判定字段何时无效。

标签的 `for` 指向单选组 ID 时不会激活该组或为其命名。可在组上用 `aria-labelledby` 引用标签，用 `aria-describedby` 引用提示。

为每个已挂载的目标分配唯一的 `id`。`<label for="email">` 将指针激活操作交给关联控件。输入框依次使用 `aria-labelledby`、`aria-label` 和关联标签获取名称。用 `aria-describedby="warning hint"` 单独提供帮助文本。两种引用属性均按阅读顺序用空格分隔多个 ID。文本更新或条件挂载变化时，名称和描述会重新计算。参见[字段示例](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/FieldRefs.rv)。

标签可独立展示。动态 `:for` 为空字符串时解除关联。标签的动态 `:aria-label` 为空时使用可见文本作为名称。装饰子树可用 `aria-hidden="true"` 保留画面并从外层可访问名称中排除。CLI 的 `accessibilityHidden` 包含祖先传递的隐藏状态。避免隐藏可聚焦的内容。

非交互的 `<div role="alert">` 将可见文字作为即时通知，输入控件可通过 `aria-describedby` 引用其 `id`。角色为静态值，可用条件分支切换通知与普通提示。

可用 `<div role="img" aria-label="更多">` 为内联 SVG 等图形提供名称。交互控件应放在图形外。图形可切换为装饰用途时，同时绑定 `:aria-label="title"` 与 `:aria-hidden="decorative"`。隐藏后清除可访问名称，图形不参与 Tab 导航。

装饰性矢量图可使用[单条填充路径 SVG](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Vector.rv)。指定数值型 `viewBox`、静态 `path d`、`fill="currentColor"` 及 CSS 宽高。路径继承 CSS 颜色，包括动态内联颜色。清除内联覆盖后恢复级联颜色。外层控件应提供可访问名称。该子集不支持脚本、外部资源或任意 SVG 标记。

当前宿主为每组开关状态生成样式组合，单个窗口最多绑定四个不同的原生开关模型。普通组件私有布尔状态不占用这些位置。

从 `ruvue/timers` 按名导入 `setInterval`、`clearInterval`、`setTimeout`、`clearTimeout`。传入回调和正整数毫秒数，最大 2147483647。返回的编号仅在所属实例内用于取消。组件卸载自动取消任务。场景测试使用 `advanceMs` 推进时钟。

[Components](../crates/ruvue-backend-ruvis/examples/Components.rv) · [Instances](../crates/ruvue-backend-ruvis/examples/Instances.rv) · [Settings](../crates/ruvue-backend-ruvis/examples/Settings.rv) · [Recorder](../crates/ruvue-backend-ruvis/examples/Recorder.rv)



### 全窗口模态对话框

使用 `<dialog v-model="opened" width="100%" height="100%">` 覆盖整个窗口，通过内部弹性布局将面板居中。面板使用 `role="dialog" aria-modal="true" aria-labelledby="title"`，标题可写为 `<h2 id="title">设置</h2>`。角色用于描述面板，外围模态层管理键盘导航。

打开后首个可用后代获得焦点。Tab 和 Shift+Tab 在最上层循环，Escape 每次关闭一层并恢复原焦点。独立遮罩可使用 `<div role="group" dismiss-focus="clear" @click="hide"/>`，点击遮罩关闭最外层时清除焦点。使用 `clear` 时，关闭内层会将焦点恢复到上一层。

Ruvue 扩展 `dismiss-focus="clear-within-modal"` 需要 `backdrop-focus=1`。点击遮罩关闭对应层时，即使还有外层模态框也清除焦点。外层继续限制指针交互和 Tab 导航。按 Escape 仍会发出取消请求。`@cancel.prevent` 处理器可通过 `tasks.host().document().active_element()` 判断当前焦点，再决定是否关闭对话框。

在宽高均为 `100%` 的模态 `dialog` 上可显式设置 Ruvue 扩展 `restore-focus="false"`，需要 `modal-restore-focus=1` 和 `tab-origin=1`。关闭时直接清焦，不先聚焦触发器。下一次 Tab 按逻辑树顺序从原对话框的位置继续，Shift+Tab 反向查找。例如 Open、对话框、After 依次排列，正向到 After，反向到 Open。外层模态仍限制可聚焦范围。省略该属性或写为 `"true"` 保持默认恢复策略。

Ruvue 扩展 `tab-origin="end"` 适用于视口模态框或启用 `trap-focus` 的手动弹层，需要 `tab-origin=1` 和 `tab-origin-end=1`。仅当初开时无焦点或已设置 `restore-focus="false"`，并且卸载后没有焦点时生效。下一次 Tab 或 Shift+Tab 会按当时的可聚焦范围选择最后一个顺序停靠点。该策略不插入 DOM 节点，不改变正常还焦，省略时沿用原起点。

测试时可按角色区分同名目标，例如 `{"assertStyle":{"label":"设置","role":"Heading","fontSize":20}}`。

### 悬停提示

把 `<dialog popover="hint" v-model="shown" width="auto" height="auto" gap="4px">` 放在触发器之后。默认位置为上方居中，省略间距时为零。用非交互的 `<div role="tooltip">` 包裹提示文字。提示可检测悬停，保持焦点并允许点击穿透。Escape 或另一提示替换当前提示时，先将模型写回 false，再调用 `@close`。每个场景同时只显示一个提示。

单根插槽支持转发 `@pointerenter`、`@pointerleave`、`@focus`、`@blur`、`aria-label` 和 `aria-describedby`。用共享模型记录当前提示。候选事件路由传递 PointerEvent 或 FocusEvent 的投影，拒绝布尔参数。所需 Ruvis 能力见[事件表](reference/events.zh-CN.md)。延时使用 `ruvue/timers`。描述 ID 按顺序合并去重。若提示关闭时仍需描述，请引用通过 `v-show` 保持挂载的文字节点。CLI 测试可用 `{"assertHidden":{"label":"Copy link","role":"Tooltip"}}`，`assertVisible` 支持相同选择器。

### 锚定菜单

弹层与触发器放在同一个容器内，紧跟触发器并设置 `popover="auto"`。宽高分别支持正像素值和按内容测量的 `auto`，尺寸受视口约束。高度还支持绑定正数。可选间距为非负像素值，默认 4px。原有 `width="100%"` 列表在未指定间距、位置、自动高度及自动聚焦时仍保留触发器焦点。

用 `placement="above-center"`、`below-start` 或 `right-start` 指定优先位置，空间不足时可翻转。绑定字符串 `:placement="position"` 可在打开期间换向并保留焦点。添加 `autofocus` 后，仅在打开时按 Tab 顺序聚焦首个可用后代。Escape 和点击外部空白恢复焦点，点击外部控件时焦点转到该控件。组件内可将 `v-model` 绑定到可写的 `defineModel<boolean>`，原生关闭会同步父值。

用 `placement="right-start,left-start,above-center"` 按顺序尝试物理位置。左右侧用 `start`（上）、`center`（中）或 `end`（下），上下侧用 `left`、`center` 或 `right`。列表至少两项，不能有空项或 `below-start` 等逻辑位置。绑定字符串也使用此语法。调用方按需要的方向排列候选，锚点文字方向不会反转顺序。

优先选择第一个能完整放入的位置。若都不合适，先在主轴能放入的候选中按交叉轴溢出排序。若主轴均放不下，则选择正溢出量之和最小的位置，同分取靠前项。最后只沿交叉轴平移，主轴边缘仍可能超出视口。

布局后用 Ruvue 宿主扩展读取结果。Rust 调用 `element.selected_overlay_candidate()`，JS 和 TS 调用 `element.selectedOverlayCandidate()`。结果包含从零开始的 `index`、物理侧 `side`（`top`、`right`、`bottom`、`left`）以及平移和像素吸附前的对齐方式 `align`（`min`、`center`、`max`）。读取不会触发布局。单位置、列表更新后尚未布局或没有可见结果时返回 `None` 或 `null`。

```html
<div role="button" aria-label="Actions" aria-haspopup="menu"
     :aria-expanded="opened" aria-controls="commands" @click="show">
  <text>Actions</text>
</div>
<dialog popover="auto" v-model="opened" width="138px" height="32px" gap="0px">
  <div role="menu" id="commands" aria-label="Commands">
    <div role="menuitem" aria-label="Copy" @click="copy"><text>Copy</text></div>
  </div>
</dialog>
```

将 `opened` 绑定到可写布尔值。用 `show` 打开，需要关闭时由命令处理器写入 false。首个可用项自动聚焦，上下键循环，Home 和 End 跳到首尾。Escape 关闭并恢复触发器焦点。点击其他可聚焦控件时关闭菜单并转焦到该控件。鼠标打开时保留指针焦点样式。Tab 关闭后继续遍历。菜单支持 `group` 和 `separator`。用布尔 `aria-checked` 绑定 `menuitemcheckbox` 和 `menuitemradio`，由点击处理器控制选中和关闭。

`aria-disabled="true"` 保留焦点但禁止激活。原生 `disabled` 从导航中移除该项。按钮可独立绑定 `aria-expanded`。`aria-controls` 接受单个 ID，目标卸载时清除原生关系。CLI 可检查 `expanded`、`hasPopup` 和 `controls`。见[菜单场景](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/menu.json)。

### 多选与展开收起

父组件用 `ref<string[]>([])`，子组件用 `defineModel<string[]>({ default: [] })`。用新数组替换选中值，例如 `selected.value = [...selected.value, key]`。字符串、数值和布尔值数组可通过具名模型和类型化事件传递。数组由脚本维护，通过 `computed` 派生标量视图属性。见[数组模型](../crates/ruvue-backend-ruvis/tests/fixtures/array-model/App.rv)。

保持面板及子树挂载，切换展开类。高度过渡支持内容固有尺寸。宽度、高度、透明度和变换允许 `linear`（这里的默认值）、`ease`、`ease-in`、`ease-out`、`ease-in-out` 或 `cubic-bezier(x1,y1,x2,y2)`，两个 x 坐标必须在 [0, 1] 内。中途反向时从当前高度开始，结束后恢复目标尺寸模式。视口变更或 `display: none` 会结束过渡。使用 `advanceMs` 验证中间帧。见[展开示例](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Disclosure.rv)。

```css
.panel { height: 0px; min-height: 0px; overflow: hidden; transition: height 180ms linear; }
.open { height: auto; }
```

面板宽度过渡支持动态百分比。当两个端点均为百分比时，宽度按当前包含块尺寸计算。使用 `transition: none` 可立即取消。

```css
.fill { width: 0%; transition: width 300ms ease; }
.reset { transition: none; }
```

## 键盘与可访问状态

使用 `@keydown.arrow-down.prevent="next()"` 或 `@keyup.home="reset()"` 调用无参方法。按键筛选支持方向键及 up、down、left、right 别名，另支持 home、end、page-up、page-down、enter、space、tab、escape、esc、backspace、delete。使用 `@keydown="read"` 时，方法接收一个 `KeyboardEvent`。Rust 用 `event.keyboard().key`、`event.keyboard().code`、`event.keyboard().modifiers.shift_key` 和 `event.keyboard().repeat` 读取数据。JS 和 TS 用 `event.key`、`event.code`、`event.shiftKey` 和 `event.repeat`。若方法只需要部分字段，请显式写出调用，例如 `@keydown="record($event.code, $event.shiftKey)"`。

监听器沿焦点目标的 DOM 路径同步执行。匹配的 `.prevent` 取消可取消的默认动作，祖先仍能收到事件并读取 `defaultPrevented`。使用 `.stop` 停止传播。处理快捷键时应先检查 `isComposing`，避免干扰输入法预编辑。

使用 `<label for="read"><text>允许读取</text></label>` 关联具有 `id="read"` 的控件。标识符在挂载树内唯一。可用 `:for` 与 `:id` 绑定字符串。标签不参与 Tab 顺序，按下标签时目标获得焦点，在标签内释放才激活。目标控件仍需提供自己的可访问名称。

可点击且带标签的 div 支持 button、combobox、option、tab、checkbox、radio 和 switch。后三者使用布尔 `aria-checked`，checkbox 也接受 `mixed`。Space 抬起触发，Enter 无效。

`div role="toolbar"` 可使用 `aria-label` 或 `aria-labelledby` 命名。子按钮各自保留名称。工具栏默认水平，`:aria-orientation` 可绑定 `"horizontal"` 或 `"vertical"`。工具栏可以接收冒泡的键盘和点击事件。组件负责方向键导航和管理各项的 `tabindex`。

`button role="radio"` 通过 `aria-checked` 表达选中状态，保留按钮的键盘行为。Enter 按下时激活，空格释放时激活。祖先的点击监听器可以读取按钮的 `name` 和 `value`。选中状态由应用传入。参见 [ToolbarRadio](../tools/events/ToolbarRadio.rv)。

组容器声明 `aria-label` 和 `role="tablist"` 或 `role="radiogroup"`。组内默认共享一个 Tab 停靠点。方向键跳过禁用项，首尾循环，标签页组内 Home 和 End 到达首尾可用项。左右方向跟随文字方向。标签页默认用左右键，设置 `aria-orientation="vertical"` 后用上下键。Enter 或 Space 激活焦点标签页，点击处理器更新 `aria-selected`。单选组移动时立即激活目标，组件维护互斥状态。用 `tabindex="-1"` 排除顺序入口并保留显式聚焦，`0` 允许顺序进入。见[组导航示例](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Groups.rv)。

使用 `@focus="entered"` 和 `@blur="left"` 接收 `FocusEvent`。无参方法写成 `@focus="entered()"` 和 `@blur="left()"`。祖先可通过冒泡的 `focusin` 和 `focusout` 委托处理。移焦时先触发原目标的失焦事件，再触发新目标的聚焦事件。重复点击已聚焦目标不会再次触发聚焦事件。标签组内方向键默认只移动焦点。如需跟随焦点选中，请在聚焦处理函数中更新选择。标签需要声明选中状态。可绑定 `:aria-selected="disabled ? undefined : selected"`，使禁用时的未指定状态显示为 `null`，与显式 `false` 区分。参见 [TabFocus](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/TabFocus.rv)。

非交互的 `role="separator"` 默认为水平。可用字面量或字符串绑定将 `aria-orientation` 设为 `horizontal` 或 `vertical`。桌面无障碍树和 CLI 均提供方向信息，可通过 `assertSemantics` 的 `orientation` 字段断言。

用非交互的 `div` 和 `role="navigation"`、`role="list"`、`role="listitem"` 组织链接或按钮。容器保留子项语义，不进入 Tab 顺序。可用 `aria-label` 为导航区域命名。面包屑按钮可绑定 `:aria-current="current ? 'page' : undefined"`。`tree`、`inspect` 和 `assertSemantics` 中的 `current` 为字符串（`page`、`step`、`location`、`date`、`time`、`true` 或 `false`），省略或清除时为 `null`。Windows UI Automation 会省略显式的 `false`。

CSS Lite 支持渲染元素上的 `:first-child`、`:last-child`、`:first-of-type`、`:last-of-type` 和固定第二位 `:nth-child(2)`。插槽投影、条件渲染和带键列表展开后，按同一父元素下的顺序计数。类型取渲染后的源标签名，与组件名和类名无关。`v-show` 隐藏的节点仍占位，`v-if` 移除的节点不占位。行内文字片段不单独计数。

子组合器 `>` 仅匹配直接父子关系。例如 `.box > :deep(.edge:nth-child(2))` 匹配带 `edge` 类的第二个直接子元素，包括插槽投影后的组件根。增加中间包裹层会阻止匹配。单用空格可匹配任意深度的后代。

`<div role="group" @click="activate">` 在主指针于同组按下并释放时触发。按下普通内容会清焦，组本身不进入 Tab 顺序。请在组内提供有独立名称的键盘控件。子控件自行处理点击，禁用子控件会阻止点击穿透到组。可用 `:disabled` 单独关闭组的点击处理。用 `:focus-within:input-modality(keyboard)` 在键盘操作时为整组绘制焦点环。测试时使用 `clickAt` 或 `pointerDown` 和 `pointerUp`，按名称点击不会激活组。

切换按钮可写为 `<button :aria-pressed="pinned" @click="toggle">Pin</button>`，在事件处理器中更新布尔值。角色保持为 `Button`。`tree`、`inspect` 和 `assertSemantics` 的 `ariaPressed` 表示持续的切换状态，普通按钮为 `null`。检查结果中的 `pressed` 仅表示交互期间的按下状态。

Rust 的 `Option<bool>` 属性和 getter 保留 `aria-pressed` 三态。`None` 移除属性，`Some(false)` 表示切换按钮未按下，`Some(true)` 表示已按下。见 [OptionalPressed](../tools/events/OptionalPressed.rv)。

工具栏上的 `aria-disabled` 向辅助技术声明禁用状态。后代继承该状态，显式 false 可中断继承，原生 `disabled` 仍然优先。仅在容器声明该属性时，Tab 导航和按钮激活仍可用。需要阻止动作时由应用处理。见 [DisabledScope](../tools/events/DisabledScope.rv) 和 [TagNames](../tools/events/TagNames.rv)。


单行和多行编辑器可用 `:value="display"` 配合 `@input="edit"` 实现受控输入。方法收到输入事件。JS 和 TS 从 `event.target.value` 读取提议文本，Rust 从 `event.target().value` 读取。只接收字符串的方法使用 `@input="edit($event.target.value)"`。更新显示值对应的状态即可接受编辑，保持原值则恢复先前文本。这组绑定与 `v-model` 互斥。数值编辑器的可选数字属性保留缺省边界与显式零的区别。小数步进请使用 `ref<number>(2)` 和 `defineModel<number>()`。参见[受控编辑示例](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/ControlledEditor.rv)。

单行文本输入框支持 `role="spinbutton"`，可选填有限数值 `aria-valuemin`、`aria-valuemax`、`aria-valuenow` 和格式化文本 `aria-valuetext`。省略的上下限保持为空。模型保留编辑中的字符串，组件负责步进和校验。输入框或多行编辑器可用零参数 `@blur` 在移焦时提交编辑。模型更新先于失焦回调，失焦回调先于下一按钮的点击回调。参见[数值编辑示例](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Spin.rv)。

带标签的 `progressbar` 支持有限数值 `aria-valuemin`、`aria-valuemax`（默认 0 和 100）、范围内的 `aria-valuenow` 和可选的 `aria-valuetext`。不确定进度时省略当前值。

combobox 使用布尔 aria-expanded 及字符串 aria-valuetext，option 使用布尔 aria-selected。可用冒号绑定。展开的单选控件显式监听 Tab 时，第一次 Tab 或 Shift+Tab 由关闭处理器接管，闭合后再按才移焦。组件负责提交高亮值并更新状态。见[按键用例](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/Choice.rv)。编辑器根据 CSS color 绘制文字和插入光标，修改颜色时保留编辑历史。

[图片与资源加载](images.zh-CN.md)
