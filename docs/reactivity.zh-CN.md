# M2 原生响应式与事件

> 此页记录冻结的 Slint 后端。当前规范见 [Ruvue 语言与组件](language.zh-CN.md)

> 本文记录早期版本的行为。脚本执行、回调与引擎选择以 [M7](m7.zh-CN.md) 为准。

[English](reactivity.md) · 简体中文

[工作区设置](../examples/settings/Settings.ruvue) 使用 Slint 原生属性、绑定和回调。运行 `cargo run --locked --bin ruvue -- run examples/settings/Settings.ruvue`。用 emit 替换 run 并追加 `--target slint` 可查看生成代码。

## 从组件到窗口

```vue
<script setup>
const username = model('')
</script>
<template>
  <LineEdit v-model="username" />
</template>
```

父窗口使用 `const username = ref('Alex')` 和 `<Profile v-model:username="username" />`。输入框与 Profile 的 in-out 属性双向绑定，Profile 再与父窗口的私有属性双向绑定。两层绑定都使用 Slint 的 `<=>`。默认 v-model 在自定义组件中对应 modelValue，多个模型使用具名绑定。传入单向属性时不会回写父引用。

设置示例中的 dirty 比较两个文本值和三个开关与默认值的差异。只要有任意一项不同，状态文案就更新，Reset按钮随之启用。手动改回原值也会清除修改状态。Reset在窗口内写回五个引用。关闭后不保存，不会执行真实编辑器操作。

## 脚本子集

```vue
<script setup>
const count = ref(0)
const doubled = computed(() => count.value * 2)
function increment() { count.value++ }
</script>
<template><Window><VerticalLayout><Text>{{ doubled }}</Text><Button @click="increment">增加</Button></VerticalLayout></Window></template>
```

| 写法 | Slint 目标 | 组件内部权限 |
| --- | --- | --- |
| ref | private property | 可写 |
| computed | private property 表达式绑定 | 只读 |
| input | in property | 只读 |
| output | out property | 可写 |
| model | in-out property | 可写 |

- 使用 const，每条声明单独一行。初始值接受简单字符串、布尔值和有限数字，按下文规则推断。defineProps 的输入保持必填，input 和 model 使用初始值作为默认值。
- 脚本读写引用显式使用 .value。计算属性使用无参箭头函数，支持括号、同类型的算术与大小比较、字符串相加、严格相等和不等、布尔逻辑、嵌套条件表达式。当前不支持转义字符串、跨行表达式或任意函数调用。
- 模板中的顶层引用自动取值。文本节点使用单个完整插值，属性使用 :名称。双向绑定要求同类型的可写引用。原生 LineEdit 和 TextInput 默认对应 text，Switch 和 CheckBox 对应 checked，Slider 和 SpinBox 对应 value。其他 Slint 组件使用具名 v-model，按公开 in-out 属性校验，仅开放 string、bool、float 和 int，要求两端同型。
- Button 的 @click 和 @clicked 映射到 clicked，Switch 和 CheckBox 的 @toggled 映射到 toggled，LineEdit 的 @accepted 映射到 accepted。处理函数使用 function 声明，可接收类型匹配的标量参数，允许逐行赋值、事件调用和数值自增。
- 该阶段没有 JS 运行时。watch、异步逻辑和持久化尚未接入。

## 类型与依赖

```ts
const doubled = computed(() => (count.value + 1) * 2)
const count = ref(16777217)
const active = computed(() => count.value > 0 && doubled.value >= 10)
const progress = model(0.0)
const ratio = ref<float>(0)
```

| 声明或运算 | 原生类型规则 |
| --- | --- |
| `ref(0)`、`model(-1)` | 无小数点和指数的整数字面量推断为有符号 32 位 int |
| `ref(0.0)`、`ref(0e0)` | 含小数点或指数推断为 32 位 float |
| `ref<int>(0)`、`input<float>(0)` | ref、input、output、model 支持显式类型。整数常量在可精确表示时可用于 float 上下文。小数不能隐式写入 int |
| `+`、`-`、`*`、`/` | 两个 int 的加减乘结果为 int，除法结果为 float。不同类型的数值引用需统一声明。字符串只支持同型拼接 |
| `<`、`<=`、`>`、`>=`、`===`、`!==` | 大小比较要求数值，严格相等要求同型标量，结果为 bool |
| `!`、`&&`、`||`、`?:` | 布尔条件由 Slint 求值。逻辑运算保留短路，条件分支要求类型一致 |

这是 Ruvue 原生 UI 类型契约。已有代码如果用 `ref(0)` 接收小数，需改用 `ref(0.0)` 或 `ref<float>(0)`。控件绑定和 v-model 不改写引用类型。用 int 标注整数属性与事件。原生接口中的 number 对应 float，不能保证 JS 双精度。普通 JS/TS 执行留给宿主选择的引擎。

编译器拒绝 int 字面量越界、纯整数字面量加减乘溢出、非有限浮点数、下溢到零以及整数转 float 时的精度损失。小数仍按单精度表示。运行时表达式遵循 Slint 后端的范围和舍入规则，编译器没有对状态相关运算做动态溢出检查。例如 16777217 可以作为 int 准确保存，但除以 2 的 float 结果会舍入到 8388608。

每个组件先收集声明，再解析 computed 依赖，最后检查处理函数。允许无环前向引用。编译器检查所有可能分支，包括短路右侧，报告未知引用或完整绑定环路径。原生绑定仍按需更新。纯表达式允许指定的 Slint Math 函数，拒绝其他调用、赋值和自增自减。

## 父组件读取输出

[属性绑定示例](../examples/bindings/Bindings.ruvue) 使用 `<Snapshot ref="snapshot" :title="title" />` 和 `{{ snapshot.result }}`。模板 ref 命名一个静态子实例，可以在插值、单向属性和条件中读取它的 output 或 model。外部 Slint 组件可读取公开 out 和 in-out 标量。input、私有状态和回调不开放读取。不能给只读输出赋值或建立双向链接。

引用在当前模板内唯一，支持先读后声明。不能指向根节点、条件或循环节点及其后代。脚本内的 ref() 继续声明私有状态，模板实例引用仅限模板使用。

## 条件与列表

```vue
<script setup>
const notify = ref(true)
const channels = ref(['构建成功', '构建失败', '构建取消'])
</script>
<template>
  <Window>
    <VerticalLayout>
      <Switch v-model="notify" />
      <HorizontalLayout v-if="notify">
        <Text v-for="channel in channels">{{ channel }}</Text>
      </HorizontalLayout>
      <Text v-if="!notify">已暂停所有Build alerts</Text>
    </VerticalLayout>
  </Window>
</template>
```

- v-if 生成 Slint if，接受布尔引用或其取反。条件改变会创建或移除对应元素。持久状态应放在外层。
- v-for 生成 Slint for，支持字符串数组、固定字段对象数组和 `(item, index) in items`，索引从 0 开始。循环变量在当前元素及后代中可用于插值和单向属性绑定。ref 数组可用 `items.value = []` 等整体赋值更新。尚未实现 key、数组方法或单项双向编辑。
- 两个指令不能放在同一元素、根元素或 slot 上。复杂条件先用 computed 定义。

## 组件事件

[OptionRow](../examples/settings/components/OptionRow.ruvue) 声明 `const changed = event<string>()`，在 Switch 的 toggled 处理函数中调用 `changed(caption.value)`。父组件用 `@changed="remember"` 监听，处理函数为

```ts
function remember(name: string) {
  last.value = '最近切换 · ' + name
}
```

生成原生 callback，支持 event()、单参数和 event<[string, int]>() 等多参数事件。监听函数的参数类型和数量必须匹配。原生无返回值回调按公开签名绑定，支持带类型的处理函数或直接转发到同签名事件。无参处理函数可以忽略原生标量参数。程序写回模型不会主动发出组件事件。

[事件示例](../examples/events/Events.ruvue) 中，名称框的 accepted 回调直接转发给 confirmed，提交按钮通过 submitted 同时发送名称和份数。参数数量、顺序和类型必须匹配。原生标量返回值需要[带类型的处理函数](native-ui.zh-CN.md)。暂不支持结构体参数。

## 动态样式

```vue
<Text class="status" :class="dirty ? 'changed' : 'normal'">{{ status }}</Text>
<Text :style="{ color: dirty ? 'var(--palette-accent-background)' : 'var(--palette-foreground)' }">{{ last }}</Text>
```

静态类提供基值，条件类按对象顺序覆盖，内联样式最后生效，与 XML 属性顺序无关。条件撤销时必须有基值或显式的另一分支。

## Windows 验证步骤

1. 启动设置窗口，确认默认状态下恢复按钮禁用。
2. 切换Format on save，确认修改提示和恢复按钮启用。
3. 恢复后单独编辑用户名，确认文本变更也触发修改提示。
4. 切换三个开关后点击Reset，确认用户名恢复为Alex，三个开关依次为开、关、开，恢复按钮禁用。


5. 关闭Build alerts，检查三项提醒范围被暂停提示替换，底栏显示最近切换的控件名，修改状态使用主题强调色和粗体。
6. 再切换Format on save，检查最近切换的名称随之变化。点击Reset，确认提醒范围重新出现、最近切换提示清空并Reset样式。

## 固定字段模型和动态属性

[People 示例](../examples/people/People.ruvue) 的数组首行确定字段名和标量类型。各行字段顺序可变，模板只读。使用 ref 保存私有模型，model 将模型暴露给原生宿主。处理函数可整表替换或清空。Rust 的 VecModel 可以逐行通知变化。没有稳定行身份前拒绝字段回写。

```vue
<script setup>
const users = model([{ name: 'Ada', online: true }])
const size = ref(160)
function clear() { users.value = [] }
</script>
<template>
  <Window>
    <VerticalLayout>
      <Text v-for="user in users" class="base" :class="{ active: user.online }"
            :style="{ width: size + 'px', opacity: user.online ? 1 : 0.5 }">{{ user.name }}</Text>
      <Button @click="clear">Clear</Button>
    </VerticalLayout>
  </Window>
</template>
<style scoped>
.base { color: var(--palette-foreground); }
.active { color: #137b76; }
</style>
```
