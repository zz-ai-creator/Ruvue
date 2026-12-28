# 模板与响应式数据

[English](templates.md) · [文档](../README.zh-CN.md)

新文件使用 `.rv`，仍可显式引用 `.vue` 和旧版 `.ruvue`。组件使用一个外层模板，可选脚本和样式。应用根使用 `window`，子组件返回内容。

`window` 的静态属性 `tab-boundary` 控制非模态窗口中 Tab 和 Shift+Tab 到达首尾控件后的行为。默认 `exit` 清除焦点，`cycle` 回绕到另一端，`stop` 保持当前焦点。模态对话框保留独立焦点范围。

## 模板速查与 Vue 对照

Vue 官方参考包括[模板语法](https://cn.vuejs.org/guide/essentials/template-syntax.html)、[内置指令](https://cn.vuejs.org/api/built-in-directives.html)、[特殊元素](https://cn.vuejs.org/api/built-in-special-elements.html)和[特殊属性](https://cn.vuejs.org/api/built-in-special-attributes.html)。下表按 Ruvue 的 `lang="rust"` 组件列出支持范围。`.vue` 文件沿用原生模板规则。选择 TS 不会引入浏览器 DOM。

| Vue 官方写法 | Ruvue 原生模板 | 迁移建议 |
| --- | --- | --- |
| `{{ message }}`、`:disabled`、`@click` | 支持 | 将表达式中的业务逻辑提取为 getter 和动作。 |
| `v-if` 与 `v-for` 同节点 | 分开声明 | 将其中一个指令移到外层 `<template>`。 |
| 无键列表、遍历对象 | 需要带键的行 | 在脚本中产生带稳定 ID 的记录向量。 |
| `v-model.trim`、`v-model.number` | 暂不支持这两个修饰符 | 用 `@input` 校验、转换后写入。 |
| `<slot :item="row"/>` | 静态默认和具名插槽支持只读数据 | 用 `<template #default="{ item }">` 读取行字段。 |
| `<component :is="kind">` | 不支持运行时切换组件类型 | 静态导入候选组件，再用条件分支切换。 |
| `v-html` | 无浏览器 DOM | 显示纯文字或组合受支持的行内标签。 |

### 内置标签

点击标签可查属性、事件、默认值和子节点限制。标签名区分大小写。

<!-- native-tags -->

| 类别 | 原生标签 |
| --- | --- |
| 窗口与布局 | [`window`](../reference/elements.zh-CN.md#window) [`div`](../reference/elements.zh-CN.md#div) [`section`](../reference/elements.zh-CN.md#section) [`article`](../reference/elements.zh-CN.md#article) [`header`](../reference/elements.zh-CN.md#header) [`footer`](../reference/elements.zh-CN.md#footer) [`main`](../reference/elements.zh-CN.md#main) [`aside`](../reference/elements.zh-CN.md#aside) [`figure`](../reference/elements.zh-CN.md#figure) [`figcaption`](../reference/elements.zh-CN.md#figcaption) [`blockquote`](../reference/elements.zh-CN.md#blockquote) [`address`](../reference/elements.zh-CN.md#address) [`hgroup`](../reference/elements.zh-CN.md#hgroup) [`dl`](../reference/elements.zh-CN.md#dl) [`dt`](../reference/elements.zh-CN.md#dt) [`dd`](../reference/elements.zh-CN.md#dd) [`search`](../reference/elements.zh-CN.md#search) [`ul`](../reference/elements.zh-CN.md#ul) [`ol`](../reference/elements.zh-CN.md#ol) [`li`](../reference/elements.zh-CN.md#li) |
| 文字与导航 | [`nav`](../reference/elements.zh-CN.md#nav) [`a`](../reference/elements.zh-CN.md#a) [`text`](../reference/elements.zh-CN.md#text) [`span`](../reference/elements.zh-CN.md#span) [`strong`](../reference/elements.zh-CN.md#strong) [`b`](../reference/elements.zh-CN.md#b) [`em`](../reference/elements.zh-CN.md#em) [`i`](../reference/elements.zh-CN.md#i) [`u`](../reference/elements.zh-CN.md#u) [`ins`](../reference/elements.zh-CN.md#ins) [`small`](../reference/elements.zh-CN.md#small) [`mark`](../reference/elements.zh-CN.md#mark) [`code`](../reference/elements.zh-CN.md#code) [`kbd`](../reference/elements.zh-CN.md#kbd) [`samp`](../reference/elements.zh-CN.md#samp) [`var`](../reference/elements.zh-CN.md#var) [`cite`](../reference/elements.zh-CN.md#cite) [`abbr`](../reference/elements.zh-CN.md#abbr) [`time`](../reference/elements.zh-CN.md#time) [`data`](../reference/elements.zh-CN.md#data) [`dfn`](../reference/elements.zh-CN.md#dfn) [`p`](../reference/elements.zh-CN.md#p) [`br`](../reference/elements.zh-CN.md#br) [`hr`](../reference/elements.zh-CN.md#hr) [`h1`](../reference/elements.zh-CN.md#h1) [`h2`](../reference/elements.zh-CN.md#h2) [`h3`](../reference/elements.zh-CN.md#h3) [`h4`](../reference/elements.zh-CN.md#h4) [`h5`](../reference/elements.zh-CN.md#h5) [`h6`](../reference/elements.zh-CN.md#h6) |
| 表格 | [`table`](../reference/elements.zh-CN.md#table) [`thead`](../reference/elements.zh-CN.md#thead) [`tbody`](../reference/elements.zh-CN.md#tbody) [`tr`](../reference/elements.zh-CN.md#tr) [`th`](../reference/elements.zh-CN.md#th) [`td`](../reference/elements.zh-CN.md#td) |
| 表单与状态 | [`form`](../reference/elements.zh-CN.md#form) [`label`](../reference/elements.zh-CN.md#label) [`input`](../reference/elements.zh-CN.md#input) [`textarea`](../reference/elements.zh-CN.md#textarea) [`button`](../reference/elements.zh-CN.md#button) [`switch`](../reference/elements.zh-CN.md#switch) [`select`](../reference/elements.zh-CN.md#select) [`option`](../reference/elements.zh-CN.md#option) [`progress`](../reference/elements.zh-CN.md#progress) [`fieldset`](../reference/elements.zh-CN.md#fieldset) [`legend`](../reference/elements.zh-CN.md#legend) [`output`](../reference/elements.zh-CN.md#output) [`details`](../reference/elements.zh-CN.md#details) [`summary`](../reference/elements.zh-CN.md#summary) |
| 浮层与图形 | [`dialog`](../reference/elements.zh-CN.md#dialog) [`img`](../reference/elements.zh-CN.md#img) [`svg`](../reference/elements.zh-CN.md#svg) [`canvas`](../reference/elements.zh-CN.md#canvas) [`drawing`](../reference/elements.zh-CN.md#drawing) [`surface`](../reference/elements.zh-CN.md#surface) |

<!-- /native-tags -->

`<template>` 用于外层模板和内部结构分组，`<slot>` 是插槽出口。两者不占布局盒。`<Panel>` 等名称来自组件导入。`<script>` 和 `<style>` 是文件区块。以上名称均不计入原生标签。

### 内置标签的行为边界

内置标签的 HTML 属性名和已支持的枚举字面量按 ASCII 忽略大小写。起止标签仍须遵循 XML 配对规则。导入的组件及 PascalCase 原语保留 Props 拼写。ID、类名、路径、标签文字和表达式保持原值。内置 className 对应 class，label 的 htmlFor 对应 for。静态 data-* 和 title 保留为选择器元数据，绑定 data-* 需要匹配的 CSS 等值选择器。window 的 title 是窗口标题，其他 title 暂不弹出提示。

- em、i、cite、var、dfn 默认斜体，u、ins 使用下划线，small 缩小字号。code、samp、kbd、mark 保留类型选择器，暂不支持逐段字体族或背景。time 的 datetime 与 data 的 value 是元数据。
- 块布局别名保留原标签用于 CSS 匹配。列表有 list 和 listitem 角色，暂不生成项目符号或编号。fieldset 使用 group，需用 aria-label 或 aria-labelledby 指定名称。legend 仍是块，禁用需逐控件设置。output 只显示绑定值，不自动计算或播报。
- 列表可以让各项分别获得焦点，也可以让焦点留在容器。前者在 `li` 上绑定 `tabindex`，Rust getter 返回 `Option<i32>` 时可以省略该属性。后者在 listbox 或 menu 容器上设置 `tabindex="0"` 和 `:aria-activedescendant`，为选项提供唯一 ID。键盘处理器更新活动 ID，选中值单独管理。使用 `aria-disabled` 时，由处理器阻止禁用项被选中。
- search、email、url、tel 复用单行编辑器，不做专用校验。size、rows、cols 接受 1～65535 的整数，基于既有编辑器度量计算后备尺寸，显式 CSS 尺寸优先。复选框维持布尔模型，由 indeterminate 或 :indeterminate 控制混合状态。
- 支持一个静态控件在挂载时请求 autofocus。hidden 移除布局盒，:hidden 接受布尔值，不与 v-show 混用。aria-hidden 保留画面并隐藏无障碍子树。aria-current 需要语义目标。aria-describedby 未解析到文本时使用 aria-description。非交互 div 的 role=heading 默认为 2 级。该角色与 h1～h6 支持字面量 aria-level 1～6，不改变标签的字形样式。
- focus 与 blur 需要可聚焦目标，pointerenter 和 pointerleave 报告指针进出，编辑器 @input 支持受控文本。[事件宿主](../reference/events.zh-CN.md) 的 @wheel 在滚动前派发，可用 @wheel.prevent 阻止默认滚动。@scroll 在偏移实际变化后通知，祖先监听用 @scroll.capture。

`div` 默认按块布局，横排可写 `display: flex; flex-direction: row`。句内混排可用 `p` 配合 `span`、`strong`、`b` 和 `br`。`canvas` 用于即时绘图，`drawing` 用于保留式图形，`surface` 承载外部窗口、位图或纹理。详见[图形](graphics.zh-CN.md)。

### Rust 模板的 10 条指令

运行[纯 Rust 示例](../../examples/template-syntax/Rust.rv)，先看到 `Empty`，点击 **Save** 后显示 `Ready` 和第一行，再点击 **Again** 后总计为 2。

```sh
ruvue test examples/template-syntax/Rust.rv --engine native --scenario examples/template-syntax/smoke.json
```

| 指令 | 示例片段 | 行为与限制 |
| --- | --- | --- |
| `v-text` | `<text v-text="summary"/>` | 在空的文字元素上显示值。拼接固定文字可用 `<text>合计 {{ count }}</text>`。 |
| `v-bind` | `v-bind:disabled="busy"`、`:disabled="busy"` | 同名可写 `:disabled`。对象写法 `v-bind="{ disabled: busy }"` 的键必须静态可知。 |
| 原生动态事件 | Rust 用 `v-on:[name].once="record($event.type)"`，TS 用 `@[name].once="record"` | 字符串字段指定注册表内的事件，空字符串解除监听。改名只重置该监听的 `.once`。TS 接收 `Event`，动态与静态标准监听均可读取下方的公共字段。 |
| `v-on` | `v-on:click="save()"`、`@click="save()"` | 支持动作参数和 `v-on="{ click: () => save() }"`。Rust、TS 和 JS 均支持静态键的对象字面量。`<Emitter v-on="{ select: both, click: both }"/>` 将两个已声明事件的全部参数传给方法。忽略参数时使用无参箭头函数。TS 和 JS 还可用 `const listeners = { select: both }` 配合 `v-on="listeners"`。键在编译时确定，调用时读取当前函数。Rust 使用内联对象。暂不支持计算键和展开。 |
| `v-model.lazy` | `<input aria-label="Title" v-model.lazy="title"/>` | 支持标准事件的宿主上，单行文本按 Enter 或失焦提交，多行文本失焦提交。用 `@input="observe($event.target.value)"` 读取草稿。[Rust](../../tools/events/Lazy.rv) · [TS](../../tools/events/LazyTS.rv) |
| `v-model` | `<input v-model="draft"/>`、`<Editor v-model:title="title"/>` | 目标可写且类型匹配。默认子模型对应 `Models.model_value`。具名模型需要子组件声明。 |
| `v-if` | `<template v-if="ready">…</template>` | 条件为布尔值，分支退出时卸载。不能与 `v-for` 写在同一节点。 |
| `v-else-if` | `<text v-else-if="busy">加载中</text>` | 紧跟 `v-if` 或上一个 `v-else-if`。 |
| `v-else` | `<text v-else>空</text>` | 无表达式，作为相邻分支链的最后一项。 |
| `v-show` | `<div v-show="expanded">…</div>` | 隐藏时保留实例和局部状态，不能放在根窗口。 |
| `v-for` | `v-for="(row, i) in rows" :key="row.id"` | 可用 `in` 或 `of`。支持标量和记录向量、嵌套行、整数范围。必须提供稳定键。 |
| `v-slot` | `<template #hint>…</template>` | 完整写法 `v-slot:hint`。子组件用 `<slot name="hint"/>` 接收，`<slot/>` 接收默认内容，`$slots.hint` 判断是否提供。 |

### 原生事件快照

Rust 可写 `record($event.type, $event.target.id, $event.currentTarget.id, $event.eventPhase)`。TS 和 JS 的方法监听器从事件参数读取相同字段。两条路径还提供 `timeStamp`（路由首次挂载以来的毫秒数）、`bubbles`、`cancelable`、`defaultPrevented`、`composed` 和 `isTrusted`。Rust 两项数值均使用 `f64`。匿名目标的 ID 为空字符串。

UI 线程在各监听器执行修饰符后记录取消状态。同一次点击中，捕获监听可能读到 `false`，稍后的冒泡监听读到 `true`。脚本回调收到排队的快照。同步取消可用 `.prevent` 或独立的 `@click="$event.preventDefault()"`。Rust、TS 和 JS 模板还支持 `$event.stopPropagation()` 和 `$event.stopImmediatePropagation()`，多个控制调用可用分号分隔。前者允许同节点同阶段的其他监听器继续执行，后者立即停止。被动监听不能取消默认动作。需要同时调用排队的方法时使用 `@click.prevent="save()"`。工作线程方法内部不能控制已结束的派发。脚本回调结束后，`currentTarget` 清空，`eventPhase` 归零。当前路由将事件标记为不受信任。参见 [Rust](../../tools/events/Common.rv) 和 [TypeScript](../../tools/events/CommonTS.rv)。

[Rust](../../tools/events/Path.rv) 可用 `@click="record($event.composedPath())"` 调用 `fn record(&mut self, path: EventPath)`。`path.ids()` 从目标排到逻辑根。`path.current_index()` 标识当前监听位置，匿名或重复 ID 也可区分。未声明 `EventPath` 参数的 Rust 方法跳过路径序列化。[TS](../../tools/events/PathTS.rv) 和 JS 每次调用 `e.composedPath()` 获得独立数组，成员为带 ID 的快照。在同一回调中，目标和当前节点与 `e.target`、`e.currentTarget` 保持对象身份一致。回调结束后该方法返回空数组。Rust 模板的 `EventPath` 参数只投影元素。文档监听的 Rust 活事件路径还包含环境目标，见[文档监听](../event-dispatch.zh-CN.md#rust-组件的文档监听)。

### 表达式、特殊属性和 Vue 差异

| 功能 | Ruvue 写法和边界 |
| --- | --- |
| 读取 | `{{ row.title }}`、`{{ rows.length }}`、`{{ rows[0].title }}`。索引前检查范围，字符串长度按 UTF-16 代码单元计算。 |
| 运算 | `count + 1`、`count === 0`、`!busy`、`ready && enabled`、`ok ? 'Yes' : 'No'`。 |
| 类与样式 | `:class="[tone, { active: selected }]"`、`:style="{ width: width, color: ink }"`。数字长度按逻辑 px 解释，动态属性范围见[能力清单](../reference/capabilities.json)。 |
| 循环身份 | `v-for="(n, i) of count" :key="n"` 中 `n` 从 1 开始、`i` 从 0 开始。每个范围声明每次更新累计最多 65,536 行。禁止负数、对象遍历、解构和索引键。 |
| 组件 | `ref="panel"` 对应组件引用，读取已提交的快照。`Props` 传入、`Models` 回写、`Emit` 发事件。见[组件与插槽](components.zh-CN.md)。 |
| 暂不支持 | `v-html`、`v-pre`、`v-once`、`v-memo`、`v-cloak`、自定义指令、除已支持的动态监听外的动态指令参数、文本 `.lazy` 以外的模型修饰符、动态插槽名、嵌套解构及插槽参数默认值、DOM 元素引用和 `<component :is="…">`。 |
| 替代方案 | 可选链、空值合并、任意方法调用和赋值放在脚本中。复杂显示值用 Rust getter 或 TS `computed`。输入转换用 `:value` 和 `@input`。条件组件用静态导入和分支。 |

### 选择脚本

纯 Rust 组件无需 JS 引擎。TS 和 JS 使用 QuickJS 或 V8。两边共用插值、属性、事件和模型等基本写法。脚本入口的 CLI 通用清单列出 `v-bind`、`v-on`、`v-model`、`v-if`、`v-for`、`v-show`。使用其他能力时请核对具体入口。TS 嵌套列表可拆成子组件，派生条件可用 `computed`。参见[成对语法示例](../reference/syntax.zh-CN.md)和[完整 Rust 模板约束](../native-views.md)。

运行 `ruvue capabilities --json` 查看 `rustView`，运行 `ruvue inspect input --json` 查询单个控件。验证组件时同时运行 `ruvue check` 和带交互场景的 `ruvue test`。

## 状态怎样改变界面

点击 **Increment** 时，`@click` 调用 `increment`，它修改 `count`。模板读取 `{{ summary }}` 显示派生值。打开 **Double** 时，`v-model` 将 `true` 写回 `enabled`，`:class` 使开关获得 `on` 类，`summary` 也随之更新。此时 `count` 本身没有翻倍。

这是运行时的数据绑定。缩窄窗口时由 CSS 媒体查询调整布局，编辑文件后由 [`--watch` 热更新](reload.zh-CN.md)替换兼容的视图。这三种变化可以分别验证，运行时绑定无需开启监听器。

### 同一模板，两种脚本

以下片段来自[纯 Rust](../../examples/counter/Rust.rv) 和 [TypeScript](../../examples/counter/Counter.rv) 组件。共用模板，脚本二选一。完整文件还包含作用域 CSS。

```vue
<template>
  <window title="Counter" width="520px" height="240px" class="app">
    <div class="page">
      <text class="title">Counter</text>
      <text>{{ summary }}</text>
      <div class="row">
        <switch class="action" :class="{ on: enabled }" v-model="enabled" aria-label="Double"><text>Double</text></switch>
        <div class="action flexLayout" @click="increment()" aria-label="Increment"><text>Increment</text></div>
      </div>
    </div>
  </window>
</template>
```

Rust 用 `&self` 读取状态、用 `&mut self` 执行动作。模板按名称读取 `summary`，不写 `summary()`。保持读取方法无副作用，避免依赖它的执行次数。

```vue
<script lang="rust">
#[derive(Default)]
struct State {
    count: i32,
    enabled: bool,
}

impl State {
    fn summary(&self) -> String {
        let value = if self.enabled { self.count.saturating_mul(2) } else { self.count };
        format!("Value: {value}")
    }

    fn increment(&mut self) {
        self.count = self.count.saturating_add(1);
    }
}
</script>
```

TypeScript 用 `ref` 保存可变值，用 `computed` 派生只读值。脚本内通过 `.value` 读写引用，模板直接使用名称。

```vue
<script setup lang="ts">
const count = ref(0)
const enabled = ref(false)
const history = []
const doubled = computed<number>(() => count.value * 2)
const summary = computed<string>(() => {
  const value = enabled.value ? doubled.value : count.value
  return `Value: ${value}`
})
function increment() {
  history.push(1)
  count.value = history.reduce((a, b) => a + b, 0)
}
</script>
```

### 如何验证

在仓库根目录运行[同一个场景](../../examples/counter/smoke.json)。两种实现都应依次显示 `Value: 0` → `Value: 1` → `Value: 2` → `Value: 4`。最后一步验证开关开启后，修改计数仍能更新派生结果。

```sh
ruvue test examples/counter/Rust.rv --engine native --scenario examples/counter/smoke.json
ruvue test examples/counter/Counter.rv --engine quickjs --scenario examples/counter/smoke.json
ruvue test examples/counter/Counter.rv --engine v8 --scenario examples/counter/smoke.json
```

## Rust 模板中如何选择绑定

| 需求 | 写法 | 注意事项 |
|---|---|---|
| 显示派生值 | `{{ summary }}` | 只读计算值不能作为 `v-model` 的写入目标。 |
| 读取属性 | `:disabled="tasks.length === 0"` | 条件需要布尔值。不要依赖数字或字符串自动转为真假。 |
| 双向编辑 | `<input v-model="draft"/>` | 文本绑定可写字符串，开关绑定可写布尔值。子组件用 `Models` 声明可写模型，`Props` 只读。 |
| 校验或拒绝输入 | `<input :value="draft" @input="edit($event.target.value)"/>` | `$event` 是 InputEvent。通过 `target.value` 传入当前文本。在 Rust 动作中决定是否写回。 |
| 执行动作 | `@click="toggle(task.id)"` | 调用已声明的动作，参数类型要匹配。把赋值、函数调用和复杂计算放入脚本。 |
| 访问第一行 | `v-if="tasks.length > 0"` | 在该分支中读取 `tasks[0].title`，避免空列表越界。 |

显示表达式支持字段、整数运算、同类型比较、布尔短路、字符串拼接与三元表达式。整数除法向零截断。不要在插值中写任意 JS、可选链或空值合并。详见 [Rust 视图契约](../native-views.zh-CN.md)。

## 列表身份与分支

Rust 支持嵌套带键循环。键使用同级唯一、稳定的整数或非空字符串，不能使用索引作键，也不能双向编辑键字段。重排后子组件状态随键移动。JS/TS 的嵌套重复请拆成子组件。

```vue
<div v-for="(task, index) in tasks" :key="task.id">
  <text :class="{ done: task.done }">{{ index + 1 }}. {{ task.title }}</text>
  <button @click="toggle(task.id)">{{ task.done ? 'Undo' : 'Finish' }}</button>
</div>
```

在[任务示例](../../examples/rust-tasks/App.rv)中，动作修改 Rust 状态，模板将值投影到文字和属性。重排时键应跟随任务，位置可变时避免用索引作身份。复杂计算放入 Rust 只读方法。

视图读取派生值时调用 getter。不要依赖具体求值次数，也不要在其中执行 I/O。动作完成后验证提交到界面的值。watch 时修改 CSS 验证文档替换，改变窗口宽度验证布局，二者都无法验证模型回写。试试[写入失败示例](workflow.zh-CN.md)。
