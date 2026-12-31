# 原生 Rust 视图

[English](native-views.md) · [计数器和 Cargo 工程](cargo-apps.zh-CN.md) · [脚本架构](rust-first.zh-CN.md)

新组件统一使用 `.rv`。同一份模板解析器也接受 `.vue`，旧项目仍可以显式引用 `.ruvue`。同一目录自动查找入口或 Rust 同目录组件时，依次尝试 `.rv`、`.vue`、`.ruvue`。显式入口和导入以实际路径为准。迁移时同步修改路径、清单和导出表。保留 `[package.metadata.ruvue]`、`ruvue.json`、`ruvue` 命令及生成的 `.rvui` 视图文档名称。

## 发布构建

`ruvue build --release` 将 Rust 视图的模板、样式和类型化绑定计划编译到应用中，运行时无需 RVUI。混合组件仍需所选脚本引擎。CLI 返回 `execution = static-rust`。发布时加 `--dynamic-view` 可继续使用外置 RVUI，分发时保留同名配套文件。开发构建和 `run --watch` 继续使用动态文档。

Rust 视图显式指定 `--dynamic-view` 构建或执行普通 `prepare` 时写入 RVUI v11。所有旧格式都需要与宿主一起重新构建。调试时查看 `ruvue emit --release --dynamic-view --json` 的 `view` 字段。热更新继续使用 JSON。

使用 `ruvue::prepared!()` 时，先运行 `ruvue prepare`。启用调试断言的构建读取开发文档，标准 `cargo build --release` 仅编译静态源码。新项目可通过 `--features dynamic-view` 读取项目 target 目录中的文档。仅发布时可运行 `ruvue prepare --release`，只生成独立的 `target/ruvue/app.rs`。返回开发模式前重新运行普通 `prepare`。使用 `compile_rust()` 构建脚本时，Release 默认静态，`RUVUE_DYNAMIC_VIEW=1` 可切换到内嵌文档。

Windows CLI 图形发布和新建 Cargo 项目默认使用 GUI 子系统。通过 CLI `--console` 或 Cargo `--features console` 开启控制台。已有 Cargo 工程自行管理入口，可在 `ruvue::prepared!()` 前加入下列属性，并在 Cargo.toml 的 features 中声明 `console = []` 和 `dynamic-view = []`。

```rust
#![cfg_attr(all(windows, not(debug_assertions), not(feature = "console")), windows_subsystem = "windows")]
```

默认发布保留 Cargo 的速度优先和栈展开设置。体积优先可用 `ruvue build --size` 或 `cargo build --release --config /path/to/Ruvue/apps/cli/size-profile.toml`。[体积配置](../apps/cli/size-profile.toml) 启用 s、fat LTO、单代码生成单元和 panic abort。panic 将终止整个进程，无法捕获并转为任务错误，也不会展开栈或执行栈展开期间的析构清理。普通 Result 错误不受影响。

### Windows MSVC 运行库

安装版用 `ruvue build --release` 沿用 Cargo 配置，通常动态链接 CRT。便携版用 `ruvue build --release --static-crt` 或 `ruvue build --size --static-crt`。CRT 链接与 UI 编译方式、`--console` 和体积优化独立。CLI 选择自身的 MSVC 目标和独立缓存，在 Cargo 解析目标端 rustflags 后追加参数。环境变量 `RUSTC_WRAPPER` 指定的包装器会串联执行。若仅在 Cargo 配置文件中设置了包装器，需显式设置该环境变量以保留它。用 `dumpbin /dependents` 核对直接导入项。第三方 DLL 仍可能依赖额外运行库。

Cargo 应用可在生效的参数列表中追加 `-Ctarget-feature=+crt-static`。x64 没有其他参数时可直接执行以下命令。

```powershell
cargo build --release --target x86_64-pc-windows-msvc --config 'target.x86_64-pc-windows-msvc.rustflags=["-Ctarget-feature=+crt-static"]'
```

将 `RUVUE_STARTUP_TRACE` 设为可写文件路径即可记录一次桌面启动。记录以生成入口为起点的纳秒时间戳、首次回调和已挂载应用状态的首次提交。布局计算为耗时。动态视图另记录文档读取、解析和解码。

## 运行示例

安装匹配版本的 CLI，按 [CLI 说明](cli.zh-CN.md) 配好 Ruvis 源码路径。在仓库根目录执行以下命令。

```sh
ruvue check examples/rust-tasks/App.rv --json
ruvue test examples/rust-tasks/App.rv --scenario examples/rust-tasks/test.json --json
ruvue run examples/rust-tasks/App.rv --watch
```

在窗口中添加两条任务。把 [App.rv](../examples/rust-tasks/App.rv) 中的 `First` 改成 `Top`，再修改 [Entry.rv](../examples/rust-tasks/Entry.rv) 中的 `gap`。保存后，文本与间距应更新，两条任务仍在。反转列表后可以按原任务标识完成或删除任务。

## 模板与脚本分工

```vue
<Entry v-model="draft" :label="form.label" @submit="add">
  <template #heading><text>{{ form.label }} ({{ tasks.length }})</text></template>
  <text v-if="draft !== ''">Draft {{ draft }}</text>
</Entry>
<div v-for="(task, index) in tasks" :key="task.id">
  <text>{{ index + 1 }}. {{ task.title }}</text>
  <button @click="remove(task.id)">Remove {{ task.title }}</button>
</div>
```

- 在 `<script lang="rust">` 中写普通 Rust 模块，或用 `src="./state.rs"` 指向外部文件。用 `fn init() -> State` 或 `Default` 创建状态。模板读取 `i32`、`bool`、`String`、本地结构体字段和只读 getter。复杂逻辑留在 Rust。
- 原生模板采用 Vue 表达式的一个子集。支持插值、属性绑定、对象形式的 class 和 style、条件分支、`v-show`、布尔短路、同类型比较、整数运算、字符串相加和三元表达式。条件必须是布尔值，整数除法向零截断。表达式不能执行任意 JS、赋值或调用 Rust 函数。事件处理器允许具名调用、类型匹配的参数和相应事件的 `$event`。
- `v-for` 可以嵌套，数据源可用 `Vec` 标量列表、记录列表、记录中的列表或整数范围。键在同一父项内必须是唯一的非空字符串或整数，不能使用位置索引。先用 `v-if="tasks.length > 0"` 保护 `tasks[0].title`。列表重排时，子实例和表单写回跟随键。不要通过双向绑定改键。
- `input` 与 `textarea` 绑定字符串，复选框与 `switch` 绑定布尔值。单选框的静态 `value` 为字符串，动态 `:value` 支持 `String` 或 `i32`，必须与可写模型同型。受控文本输入用 `:value="label" @input="edit($event.target.value)"`。此写法传入字符串。需要事件对象时写 `@input="edit"`，让 Rust 方法接收 `InputEvent`。原生 `change` 在提交时单独派发。
- 在父模块中写 `use crate::views::Entry;`，支持显式别名。子组件用 `struct Props` 声明只读输入，`struct Models { model_value: String }` 接收默认双向绑定。返回 `Emit::Submit(title)` 的动作触发父组件的 `@submit`。默认和具名插槽中的绑定在调用者作用域求值。相同组件的多个实例各自持有状态。卸载后再次挂载会重新初始化。
- `ruvue new` 默认创建 Rust 工程。纯 Rust 组件树无需 VM，支持同目录组件和已准备的跨包 Rust 组件库。可用 `--lang ts` 或 `--lang js` 显式创建脚本工程。
- Rust 父组件可用 `use crate::views::Counter;` 引入同目录的 TS/JS 组件。脚本父组件可用 `import { ClearField } from "kit"` 引入已准备的 Rust 库组件。混合树选择 `--engine quickjs` 或 `--engine v8`，用 `check --json` 检查 `behavior` 和 `requiresVm`。`--engine native` 拒绝依赖脚本的组件树。
- 混合路径支持标量属性、模型、事件和只读组件快照。完整 Vue 运行时和集合引用尚未开放。用 `ruvue capabilities --json` 查看 `rustView.scriptAdapter`。

## Rust 组件包

库直接依赖与宿主同源同版本的 `ruvue-runtime`。在 `[package.metadata.ruvue.components]` 中声明 `Counter = "src/Widget.rv"`。已有 `src/index.ts` 静态导出可以同时使用，公开名重复会报错。库的 `src/lib.rs` 根部加入 `include!("../ruvue-generated/views.rs");`。在库目录运行 `ruvue prepare`，分发时带上生成的 Rust 模块和组件源文件。Rust 行为或注册列表变化后重新准备。

应用通过 Cargo 直接依赖 `kit`，脚本中写 `use kit::views::Counter as Editor;`，模板用 `<Editor/>`。工厂在库内编译，库的 `crate::`、特性和依赖保持原义。crate 根的 `views` 名称留给生成模块。参见[两包实测](../tools/check-rust-library.py)。

## Rust 组件引用

[父组件](../apps/cli/tests/fixtures/rust/refs/App.rv)使用 `<Counter ref="counter"/>`，声明 `struct Refs { counter: Option<Snapshot> }`。本地 `Snapshot` 的命名标量字段与[子组件](../apps/cli/tests/fixtures/rust/refs/Counter.rv)的 `struct Exposed` 一一对应。子组件用只读 `fn expose(&self) -> Exposed` 提供快照。普通字段、方法和整个状态均不会自动公开。

父级通过 `&Refs` 读取最近一次提交的快照。首次求值为 `None`，视图提交后先发布引用再执行 `mounted`。快照变化会触发新一轮求值。`v-show` 保留引用，`v-if` 卸载清空，重挂载后按新实例读取。引用名在声明方内唯一，循环中的引用要求同一行深度的局部父组件。当前不提供同名数组引用、跨组件可写借用或元素命令。

## Rust 只读上下文

[可运行示例](../apps/cli/tests/fixtures/rust/context/App.rv)中，祖先声明 `fn provide_tone(&self) -> i32`，后代声明 `struct Inject { tone: i32 }`。后代模板可直接读取 `tone`，派生值、事件和生命周期方法可接收 `&Inject`。提供者也可以是读取 `&Props` 的自由函数。键按 Rust 字段名匹配，类型限已有标量，值变化参与增量更新。应用根不能要求注入。

[可选注入](../tools/events/OptionalInject.rv) 使用 `struct Inject { field_required: Option<bool> }`。按渲染祖先就近查找 `provide_field_required`，包含包裹插槽的提供者。没有提供者时传入 `None`。提供者类型错误仍报错。显式属性优先可用 `props.required.or(ctx.field_required).unwrap_or(false)`，显式传入的 `false` 会保留。

编译器沿渲染祖先选择最近的同名提供者，包括承接插槽的组件。缺少提供者或最近提供者的类型不匹配都会在组件使用处报错。插槽表达式仍由声明方求值。当前仅传只读值，不传服务对象或命令。

## Rust 生命周期

按需声明钩子，见[父组件](../apps/cli/tests/fixtures/rust/lifecycle/App.rv)与[子组件](../apps/cli/tests/fixtures/rust/lifecycle/Panel.rv)。这些名称保留给框架，模板不能将其当作普通事件调用。

```rust
fn mounted(s: &mut State, p: &Props) { s.title = p.name.clone(); }
fn props_changed(s: &mut State, p: &Props) { s.title = p.name.clone(); }
fn unmounted(s: &mut State) { s.title.clear(); }
```

也可以写成使用 `&mut self` 的 `State` 方法。钩子返回 `()`，可接收 `&Props` 与 `&Models`，前两个钩子还可接收 `&mut Tasks<State>`。界面同步成功后，工作线程按子先父后的顺序执行 `mounted`。每批已提交的父级输入变化触发一次 `props_changed`。回调中的写入在下一轮更新，连续回调上限为 64 轮。`v-show` 保留实例和定时器。移除组件时先取消任务再执行 `unmounted`。拒绝的热更新不会挂载候选实例。自定义 Worker 宿主需在界面同步成功后调用 `commit_view()`，返回 true 时继续接收下一轮更新。

## 受控模型与编辑历史

`rustAbi` 版本 1 按公开名记录 Rust 输入和事件参数的类型。`f32` 和 `f64` 分开校验，只允许有限值，算术运算要求两侧同型。模板中非整数小数字面量为 `f64`，整数为 `i32`。要传 `f32` 时可使用对应 Rust 字段或显式类型的取值函数。见[浮点端口测试](../apps/cli/tests/fixtures/rust/float-ports/App.rv)。

Rust 对外输入用 ASCII 蛇形命名，事件用大驼峰命名。`file_name` 在调用处可写 `fileName` 或 `file-name`，`URLChanged` 可写 `@urlChanged` 或 `@url-changed`。组件接口使用小驼峰公开名，`rustNames` 保存对应 Rust 标识符。会产生同一公开名的声明在编译时拒绝。见[跨组件调用与具名插槽](../apps/cli/tests/fixtures/rust/public-names/App.rv)。

`Props` 与 `Models` 的字段可声明为 `Option<bool>`、`Option<i32>`、`Option<f32>`、`Option<f64>` 或 `Option<String>`。省略时 Rust 收到 `None`，传入零值仍为 `Some`。省略模型值时，子组件本地保存更新，`@update:checked` 仍可监听。模板直接读缺省字段时使用类型零值，需区分存在性或给出自定义默认值时请用接收 `&Props` 或 `&Models` 的 Rust 取值函数。见[可选输入测试](../apps/cli/tests/fixtures/rust/optional/Choice.rv)。

子组件在 `Models` 中声明 `model_value: String`。父级可用 `<Field v-model="title" />` 直接写入，也可把决定权留给 Rust 动作。

```vue
<Field :model-value="title" @update:modelValue="request" @change="changed" />
```

子组件中的 `<input v-model="model_value" />` 自动提出一次更新请求。需要自行决定事件顺序时，改用 `<input :value="model_value" @input="edit($event.target.value)" />` 和普通 Rust 返回值。

```rust
struct Models { model_value: String }
enum Emit { UpdateModelValue(String), Change(String) }

fn edit(value: String) -> Vec<Emit> {
    vec![Emit::UpdateModelValue(value.clone()), Emit::Change(value)]
}
```

`request` 可接受、改写或忽略请求。即使父级拒绝，`changed` 仍会收到原请求。直接 `v-model` 先写入父级，再通知可选的更新监听器。只绑定值时本地状态跟随该值的实际变化，修改其他属性保留本地编辑。命名字段 `checked: bool` 可用 `v-model:checked` 或 `:checked` 加 `@update:checked`。更新事件只接收一个同型标量。

文本输入框和文本域可用 `:value.prop` 在输入监听器执行后显式写回 DOM 值。改值后光标移到末尾，同值保留选区，预编辑仍归编辑器管理。普通 `:value` 和 `v-model` 沿用原生确认方式。

非输入法合成期间，若 keydown 监听器修改了直接绑定的标量，编辑器会在按键默认动作前更新值及所绑定的数值型 ARIA 状态。列表行局部绑定仍按常规更新周期发布。

原生渲染器的 `clip-path: inset()` 支持一至四个百分比或零值。具备 `clip-inset` 能力时还支持 px 和 `inset(calc(100% - 2px) 0 0)` 等混合值，百分比以变换前的本地边框盒为准，尺寸变化时重算。相对两边合计占满盒子时，空裁剪会阻止子树绘制和指针命中，保留布局和键盘导航。用 `clip-path: none` 清除裁剪。目前不支持圆角裁剪语法。

运行中的编辑器原位确认或校正输入。接受保留本次历史，改写按字素边界映射选区，拒绝恢复本批输入前的选区和撤销、重做记录。没有待确认编辑时，父级赋予不同的值会开始新历史。预编辑不写入模型。见[完整示例](../apps/cli/tests/fixtures/rust/controlled/App.rv)。

## Rust 子组件的根节点

[完整场景](../apps/cli/tests/fixtures/rust/bindings/App.rv) 中父子脚本都使用 Rust。以下是其中的三种绑定。

```vue
<Panel :hidden="locked" v-show="visible" class="outer" :class="{ large: wide }"
       :style="{ color: wide ? '#316293' : '#26384a' }" />
<Action :aria-label="status + ' button'" :disabled="locked" id="trigger"
        style="height: 36px" :style="{ width: width + 'px' }" @click="resize()" />
<input v-for="item in options" :key="item.id" type="radio" :aria-label="item.name"
       v-model="selected" :value="item.id" :disabled="item.locked" @change="record(item.id)"/>
```

- 调用方的表达式读取父组件和当前行。声明过的普通属性、双向绑定和事件由 `Props`、`Models` 和 `Emit` 接收。其余支持的属性传给单一根元素。可用的 `id`、`aria-*`、`disabled`、焦点与键盘事件等仍须符合该元素的约束。用 `ruvue capabilities --json` 中的 `rustView.componentRoot` 查名单。
- 根节点的类和样式保留，调用方可追加类及行内样式，覆盖同名普通属性。父子两侧的 `v-show` 都为真才显示。隐藏保留实例及本地状态。需要卸载时用 `v-if`。
- 同一阶段中，根元素自身的原生监听先于父组件透传的监听执行。stopImmediatePropagation() 阻止后续监听。显式声明在 `Emit` 中的同名事件由组件接收。未知属性、错误的值类型和未支持的 `@update:*` 会在编译视图时报告。
- 单选项按模型归属分组。同一模型的选项可由循环生成。不同组各自绑定 `group.picked` 时，内层选项值即使相同，方向键和写回仍按组隔离。选中后先写入模型，再向 `@change` 传递同型新值。

## 嵌套循环与模板边界

以下片段可放在布局容器内。[完整示例](../apps/cli/tests/fixtures/rust/nested/App.rv) 使用普通 Rust 的 `Vec<Group>` 和 `Group.items: Vec<Item>`。内层可以读两级行和索引。不同组可以有相同的 `item.id`。更新输入框时按各层行键查找当前记录，重排不会把写入转到另一组。

```vue
<template v-for="(group, g) of groups" :key="group.id">
  <text v-text="group.id + ' (' + group.items.length + ')'" />
  <template v-if="group.open">
    <div v-for="(item, i) in group.items" :key="item.id">
      <input :aria-label="'Edit ' + group.id + item.id" v-model="item.title" />
      <button @click="pick(group.id, item.id, g, i)">Pick {{ item.title }}</button>
    </div>
  </template>
</template>
```

| 写法 | Rust 模板支持范围 |
| --- | --- |
| `<template v-if>`、`v-else-if`、`v-else`、`<template v-for>` | 多个元素直接加入真实父节点，保持迭代顺序。分组不创建布局盒。需要同时筛选和遍历时嵌套两层。 |
| `v-for="(n, i) in count"` | `in` 与 `of` 均可。整数范围从 1 开始，索引从 0 开始，使用 `:key="n"`。为限制大整数产生的分配，每个范围声明一次刷新累计最多 65,536 行，负值报错。 |
| `v-text`、插值 | 空文字元素支持 `v-text`。支持模板字符串、字符串与整数或布尔值拼接、按 UTF-16 码元计数的字符串 `.length`、多级列表下标。访问可能越界的元素前先检查长度。 |
| `:disabled`、`v-bind="{ disabled }"`、`v-on="{ click: () => save() }"` | 支持同名属性简写和键名静态的对象字面量。 |
| `:class="[tone, { bold: wide }]"` | 支持字符串、布尔条件对象、数组与三元组合。字符串字段按空白分词，在当前样式作用域中筛选适用的类。显式类仍校验样式。每个节点最多 8 个局部类条件，类很多时优先用显式对象。 |
| `<template #hint>`、`<template v-slot:hint>`、`$slots.hint` | 在调用点判断是否传入静态插槽，支持默认和具名内容。支持[只读数据解构](guide/components.zh-CN.md)，暂不支持动态插槽名。 |

目前不支持无键循环、对象枚举和解构、除已支持的动态监听外的动态指令参数、文本 `.lazy` 以外的 `v-model` 修饰符、`v-once`、`v-pre`、`v-memo`、元素引用、动态组件和内置过渡组件。`v-html` 没有原生 HTML 渲染目标。表达式仍是类型检查过的子集，暂无可选链、空值合并、任意方法调用和内联赋值。可用 Rust getter、具名动作或 `:value` 搭配 `@input` 表达业务逻辑。

Rust 的 `@click="record"` 会传入事件，适用于接收活动事件的方法。没有模板参数的动作写成 `@click="resize()"`，传行数据时写 `@change="record(item.id)"`。组件声明的事件按其载荷调用。`.stop`、`.prevent`、`.self` 按书写顺序处理，`.capture` 选择捕获阶段。不能把 `.passive` 与 `.prevent` 组合。参见[事件契约](reference/events.zh-CN.md)和[激活示例](../tools/events/Activation.rv)。

## 保存后的行为

开发模式的 `run --watch` 和 `preview --watch` 监看已发现的源文件。在相同构建配置和已登记脚本集合下，模板、表达式、已有事件绑定、子组件使用位置和 CSS 更新只重新生成视图文档。语法与绑定错误会输出诊断，窗口继续使用上一次可用视图。宿主保留窗口、Rust 状态和可复用的原生控件。焦点、选区、滚动位置和已移除组件的状态不保证保留。重复的同类组件可加静态 `key` 区分实例。

改动 Rust 实现、签名或组件导入时需要重新运行命令。Cargo 按编译单元增量构建，应用单元可能重新链接。使用 `ruvue::prepared!()` 的工程每次编辑后先运行 `ruvue prepare`，再执行 Cargo。只运行 Cargo 会沿用上次生成的视图。

纯 TS/JS setup 与混合树使用同一套 Rust 视图更新协议。`ruvue run App.rv --engine quickjs --watch` 和 `ruvue preview --manifest-path ./Cargo.toml --engine v8 --watch` 均可直接启动，无需 Rust 包装组件。省略 `--watch` 可继续使用普通脚本入口。纯 Rust 工程无需 JS VM。

模板和 CSS 编辑复用兼容的组件状态。脚本逻辑变化会重建受影响的闭包和依赖上下文，修改根脚本可重置整个根状态。候选初始化失败时旧视图仍可用，脚本对外部 I/O 和全局变量的写入无法回滚。新模式支持 Rust 视图适配器的脚本子集。更换引擎、原生能力、Cargo 依赖图或已注册的组件表需要重新启动。发布和 prepared 宿主均不带更新接收器。

单份文档仍限 128 MiB，已取消会话 256 次及累计 128 MiB 的限制。旧文档可释放，符号池有独立的容量限制。

## 原生增量更新

Rust 动作仍然使用普通的 `&mut State`。执行动作后，运行时重新检查所属实例。直接的字段绑定还可以定位到具体字段。子组件只在输入改变或模型需要校正时接收新参数。未受影响的实例保留上次投影、私有状态和事件路由。getter 应当只读、可重复求值，依赖项要通过状态和参数显式传入。不要在 getter 中发送事件或依赖调用次数。

列表使用稳定键比较两次发布的内容。同一批事件只发送最终变化。独立的平面列表可以只规划变化行及交互涉及的行。嵌套循环、跨节点引用、结构选择器和影响整组样式的变更会扩大规划范围。整表更小时直接发送完整快照。普通 Rust 动作可以修改向量的任意位置，运行时仍可能读取并比较整个向量。

## 实例任务和定时器

运行 `ruvue run examples/rust-jobs/App.rv`。在 Rust 动作参数里声明 `&mut Tasks<State>`，方法也可写成 `&mut Tasks<Self>`。宿主自动提供这个参数，模板照常写 `@click="convert()"`。声明此参数的脚本可直接使用 `Tasks`、`Cancellation` 和 `TaskError`。

```rust
fn convert(state: &mut State, tasks: &mut Tasks<State>) {
    let message = state.message.clone();
    state.result = "working".into();
    let request = tasks.latest("convert", Some(5000),
        move |_| message.to_uppercase(),
        |s, value| s.result = value.unwrap_or_else(|_| "failed".into()));
    if request.is_err() {
        state.result = "busy".into();
    }
}
```

| 方法 | 行为 |
| --- | --- |
| `latest(key, timeout, job, apply)` | 取消同键旧请求，只允许最新结果写回。 |
| `ordered(key, timeout, job, apply)` | 任务可并行运行，回调按同键提交顺序执行。前项未完成时，后项暂存。 |
| `after(key, ms, callback)`、`every(key, ms, callback)` | 用一次或重复定时器替换同键工作。周期为正整数毫秒，最大值为 `u32::MAX`。 |
| `cancel(key)` | 取消本实例同键任务和定时器，重复调用有效。取消后不执行回调。 |

每个实例独立使用静态字符串键。建议一个键只用一种策略。`timeout` 为可选毫秒数，`None` 表示无超时。启动时处理返回的 `Result`。每个窗口最多 1,024 个注册项、16 个运行中的后台任务，超出返回 `Busy`。启动线程失败返回 `Unavailable`，无效时长返回 `InvalidDelay`。

后台闭包和返回值需要 `Send + 'static`，通过 `move` 捕获拥有所有权的输入。耗时工作可以调用 `token.is_cancelled()` 尽早结束。已在执行的阻塞操作不会被强制中断，直到线程结束仍占用运行名额。超时以 `Err(TaskError::Timeout)` 交付一次，可展开的后台 panic 转为 `Err(TaskError::Panicked)`。回调在组件工作线程上接收可变状态，可以捕获仅在本线程使用的值。回调只更新本地状态，应快速返回。

按键重排、`v-show` 隐藏和保留实例的视图更新都保留任务。实例卸载、替换或窗口关闭时释放注册并取消工作。回滚失败的视图替换会保留原实例的任务。重新插入同键行不会收到旧请求的结果。

桌面宿主由后台完成信号唤醒。离屏场景使用 `{"awaitTasks":true}` 主动交付后台结果，至多等待 5 秒。这个检查点不推进虚拟时间。`{"advanceMs":100}` 只推进时钟，允许在交付前确定性地检查加载态和超时。先把时间推进到截止点会使未交付的请求超时，即使后台计算已经结束。详见[完整场景](../examples/rust-jobs/test.json)。

## 捕获拖动

时间轴拖动使用指针事件。按下时记住起点和原值，未按下时忽略悬停移动。

```html
<button @pointerdown.capture="begin($event.clientX)"
        @pointerdown="$event.currentTarget.setPointerCapture($event.pointerId)"
        @pointermove="scrub($event.clientX)"
        @pointerup="commit()" @pointercancel="revert()">Scrub</button>
```

修饰符 `.capture` 选择事件捕获阶段。内联调用 `setPointerCapture` 同步捕获指针，移出控件后仍可收到移动事件。释放或取消会结束捕获。使用客户区逻辑坐标计算位移。捕获本身不会阻止点击。见 [Timeline.rv](../examples/rust-workbench/kit/src/Timeline.rv)。

### 数据拖放

以下示例需要同时提供 `drag-events=1` 和 `drag-effects=1` 的 Ruvis 工作树。源端限定允许的操作，目标端在 dragover 中接收拖动，在 drop 中处理数据。源端通过 dragend 获取最终结果。取消 dragstart 后不会收到 dragend。

```html
<div :draggable="enabled"
     @dragstart.capture="$event.dataTransfer.effectAllowed = 'copyMove'"
     @dragstart="$event.dataTransfer.setData('text/plain', 'Parcel')"
     @dragend="finish($event.dataTransfer.dropEffect)">Source</div>
<div @dragover.prevent="$event.dataTransfer.dropEffect = 'move'"
     @drop.prevent="receive($event.dataTransfer)">Target</div>
```

内联写入在事件派发期间执行，支持以字符串字面量调用 `setData`、`clearData`，或设置 `effectAllowed`、`dropEffect`。需要动态写入时，同步 Rust 路由监听器可使用 `ctx.data_transfer()`。排队执行的 Rust 处理器以 `fn receive(&mut self, data: DataTransfer)` 获取快照，读取 `data.get_data("text/plain")` 和 `data.drop_effect`。JS 或 TS 使用 `data.getData("text/plain")` 和 `data.dropEffect`。仅 dragstart 和 drop 可以读取文本，快照不包含原生文件路径。

`draggable` 可使用字面量或动态绑定，取值为 true、false 或自动模式。自动模式下链接提供模板声明的 URI 和纯文本，图片提供模板声明的 URI。尚未提供 HTML 序列化、图片文件导出和自动拖动选区。参见 [Rust](../tools/events/Data.rv) 和 [TypeScript](../tools/events/DataTS.rv)。

## 原生绘图

[canvas 与 drawing](guide/graphics.zh-CN.md) 支持原生绘图。现有 surface 仍用于外部表面。

## 复验

- `python tools/check-rust-updates.py <CLI> --stress` 对照 1,000 行的切换、连续编辑和反转。`--lifetime` 单独采样同一宿主内的挂载、取消和资源释放，需要 Python 的 `psutil`。Windows 实窗可运行 `powershell -NoProfile -File tools/check-rust-watch.ps1 <CLI> -Jobs` 检查结果唤醒和热更新后的计时器。

- `python tools/check-rust-updates.py <CLI> --compare` 用同一原生宿主比较全量与增量路径的逐步画面、元素及事件，分别统计工作量、中位数和第 95 百分位耗时。单独排查时可为进程设置 `RUVUE_NATIVE_FULL=1` 启用全量对照。移除该变量即恢复默认增量路径。

- `python tools/check-rust-updates.py <CLI>` 复验行首插入、撤销、重做、校正次数及列表更新成本。运行 `cargo test -p ruvue-runtime --test native_transactions` 检查同批事件、迟到写入与热更新回滚。

- `ruvue test apps/cli/tests/fixtures/rust/nested/App.rv --scenario apps/cli/tests/fixtures/rust/nested/test.json --engine native --json` 验证同键隔离、重排、事件、插槽、编辑和清空。
- `ruvue test apps/cli/tests/fixtures/rust/bindings/App.rv --scenario apps/cli/tests/fixtures/rust/bindings/test.json --engine native --json` 验证组件根节点、动态类和单选项。确认 `requiresVm` 为 `false`。
- `python tools/check-rust-view.py <CLI> --cargo` 记录实际编译单元、链接、宿主哈希和修改时间，比较换色前、换色后与恢复后的渲染结果，另经 `prepare` 检查 Cargo 工程。
- Windows 上执行 `powershell -NoProfile -File tools/check-rust-watch.ps1 <CLI>`，用 UI Automation 验证窗口、状态、错误恢复与 CSS 布局。追加 `-Components` 可核验在同一窗口增删嵌套循环、保留键控 `.vue` 子组件的状态及修改脚本时的重启提示。
- `node tools/check-vue-templates.cjs <Vue 安装目录>` 用 Vue 3.5.22 编译固定模板，并用等价数据检查嵌套循环顺序和点击参数。Vue 仅用于兼容性测试。

## 编辑时检查与错误定位

- `ruvue check App.rv --fast --json` 检查结构、模板和组件契约。返回 `checkMode: "contracts"`、`nativeChecked: false`。项目发现仍可能读取 Cargo 元数据。快速检查可以接受函数体内的类型错误。
- `ruvue check App.rv --json` 默认使用完整检查。Rust 应用对生成的检查宿主执行 `cargo check`，成功后报告 `checkMode: "full"`、`nativeChecked: true`。该命令不会链接最终应用，发布前仍应运行 build 和 test。纯脚本应用没有原生模块时，nativeChecked 为 false。库项目先运行 prepare 保持生成模块与来源同步。
- Rust 应用中可映射的 RV9002 错误优先返回用户脚本位置。file 指向 .rv 或外部 .rs，byte 至 endByte 为从零开始、右端不含的 UTF-8 字节范围。line 与 column 从 1 开始，列按 Unicode 标量计数。编辑器使用 range，行和 UTF-16 列从 0 开始。rustcCode 保存错误编号，related 列出可映射的其他位置，rustc 保存原始诊断对象及展开信息。依赖和生成代码中的位置可能仅有原始诊断。

### 编辑器中的 Rust 模块

运行 `ruvue editor App.rv --json` 读取脚本。加 `--stdin` 时标准输入是完整未保存的组件，文件名仍用于模块解析。外部 src 继续读取磁盘上的 .rs。命令沿用编译器的脚本头和路径检查，允许 Rust 函数体尚未写完。组件外层必须能解析。

将 text 作为 Rust 2024 模块提供给 rust-analyzer。内联模块需要编辑器在匹配的 Cargo 上下文中提供虚拟 .rs 文件。外部模块直接使用 file。将虚拟模块位置映射到原文时，行号加 range.start.line，只有模块第零行的列号需要加 range.start.character。列按 UTF-16 计数。若使用 UTF-8 字节，直接加 byte。写入前确认目标文件完整内容的 SHA-256 等于 sourceHash，再按倒序应用编辑。跨模块重命名仍需检查模板绑定和公开接口。

`ruvue editor App.rv --format --json` 通过 rustfmt 生成 edit，包含原文范围和 newText，不直接写入文件。格式化保留 CRLF 或 LF。可用 `python tools/check-rust-editor.py <CLI>` 在安装了 rust-analyzer、rust-src、rustfmt 和 Clippy 的机器上测试。测试用独立 Cargo 包承载虚拟模块，验证字段补全、定义跳转、三处重命名、格式化幂等和完整检查。外部模块另跑 Clippy。实测 rust-analyzer 1.100.1，临时目录仍有文件监听警告。此接口未提供 IDE 插件或自动跨模板重命名。

### 原生模式遇到脚本依赖

指定 `--engine native` 后，可达组件需要脚本引擎时，CLI 在构建前返回 `RV9003`。JSON 的 `diagnostics[0].chain` 从入口列到需要引擎的组件，`file` 和 `byte` 指向脚本块正文起点，`range` 为 UTF-16 零宽位置。将链中的脚本组件逐个迁至 Rust，或显式选择 `--engine quickjs`、`--engine v8`。修复第一条链后再次检查其余依赖。

当 CLI 完成行为选择并返回成功结果时，`context`、`check`、`emit`、`build` 和 `test` 的 JSON 共用以下字段。

- `behavior` 为 `static`、`rust`、`script` 或 `mixed`。
- `requiresVm` 表明所选应用入口是否需要脚本引擎。纯 Rust 入口和静态界面均为 `false`。
- `vmSources` 对混合入口列出带脚本适配器的组件源文件，对旧脚本入口保留脚本依赖路径，无引擎时为空数组。它描述编译期依赖，实际的创建与销毁次数要用运行时记录验证。

### 混合应用的 Cargo 入口

在同时使用 Rust 和脚本组件的应用中，用 `[package.metadata.ruvue.runtime]` 的 `engine` 选择 `quickjs` 或 `v8`。将 `ruvue` 依赖设为 `default-features = false` 并启用同名依赖特性。例如选择 `engine = "v8"` 时用 `features = ["v8"]`，应用包自身无需声明名为 `v8` 的特性。

在 crate 根保留 `ruvue::prepared!();`，从 `main` 调用 `run()`。每次先执行 `ruvue prepare` 再执行 `cargo build`。引擎选择同时写入宿主与视图文档。切换引擎需要重新准备并构建宿主。已有契约内的模板和 CSS 修改只更新视图文档。隐藏的脚本组件仍然计入引擎依赖，运行时按实际需求创建 VM。

纯 Rust 仍使用 `engine = "native"` 并关闭依赖默认特性。已有纯脚本工程沿用原入口。命令不会自动改写 Cargo 清单或迁移已有构建脚本。

## 观察已挂载元素的尺寸

窗口逻辑尺寸变化使用 `<window @resize="refresh()">`。要观察已挂载的
`<div id="panel"/>`，在首次布局完成后调用下面的 start。Rust 方法放在
状态类型的实现中，状态包含 `width: f64` 字段。

```rust
fn start(&mut self, tasks: &mut Tasks<Self>) {
    let Some(panel) = tasks.host().document().get_element_by_id("panel") else { return };
    let Some(observer) = panel.observe(app::ObservationKind::Resize) else { return };
    tasks.on_web_ready("panel-size", &[ruvue_runtime::tasks::WebSource::Layout], move |state| {
        if let Some(rect) = observer.take_record().and_then(|entry| entry.content_rect) {
            state.width = rect.width;
        }
    }).unwrap();
}
fn stop(&mut self, tasks: &mut Tasks<Self>) {
    tasks.cancel("panel-size");
}
```

以下 JS 示例使用运行时的内容盒选项。当前 TypeScript 声明范围较窄，见[可通过类型检查的用法](layout-events.md)。

```js
import { document } from "ruvue/host"
const width = ref(0)
const observer = new document.defaultView.ResizeObserver(([entry]) => {
  if (entry.contentRect) width.value = entry.contentRect.width
})
function start() {
  const panel = document.getElementById("panel")
  if (panel) observer.observe(panel, { box: "content-box" })
}
function stop() { observer.disconnect() }
```

上述内容盒与设备像素尺寸使用 Ruvis `layout-boxes 1` 和 `intersection-geometry 1`。只提供布局边界的宿主不能推断这两个值。
引用绑定到一次挂载。重排保留订阅，替换元素后需要重新获取引用并订阅。

布局完成后，观察器按订阅顺序交付尺寸发生变化的目标。内容盒与边框盒使用变换和裁剪前的逻辑尺寸。
可选 `BorderBox` / `border-box` 或 `DevicePixelContentBox` /
`device-pixel-content-box`，只有所选尺寸改变才触发通知。非零尺寸的目标隐藏后报告零尺寸。
取消订阅会丢弃待交付结果。组件工作线程执行回调，变化可能合并，也可能在呈现后交付。
尚未实现浏览器绘制前按深度迭代和尺寸观察循环错误。
完整示例见 [Rust](../tools/events/Observe.rv) 和 [TypeScript](../tools/events/ObserveTS.rv)。
