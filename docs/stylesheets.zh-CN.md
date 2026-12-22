# 样式共享、层叠与组件复用

[公开模块](modules.zh-CN.md)

[English](stylesheets.md) · [基础元素](reference/elements.zh-CN.md) · [CSS Lite](css-lite.zh-CN.md)

字体整图对照仍有差异，详见[字体预设验收](#字体预设验收)。

## 统一资源解析

四类导入共用编译期 Resolver。先根据声明文件确定所属包，再解析路径和公开导出，最后按资源类型校验。图片沿用同一规则。

| 导入类型 | 用法 | 公开入口 |
|---|---|---|
| Cargo 库 | `import { Tile as Card } from "kit"` | exports 指定的静态组件索引 |
| 组件 | `import Local from "@/Local.vue"` | .rv 或 .vue 文件，跨包使用具名组件 |
| 脚本 | `import { label } from "kit/labels.ts"` | scripts，支持 .ts 和 .js |
| 样式 | `import "kit/theme.css"` 或 `@import "kit/theme.css";` | styles，支持 .css |

库的 Cargo.toml 可以声明以下公开入口和本地别名。

```toml
[package.metadata.ruvue]
exports = "src/index.ts"

[package.metadata.ruvue.alias]
ui = "src/components"

[package.metadata.ruvue.scripts]
"labels.ts" = "src/labels.ts"

[package.metadata.ruvue.styles]
"theme.css" = "src/theme.css"

[package.metadata.ruvue.images]
"mark.svg" = "assets/mark.svg"
```

- `./` 和 `../` 相对当前声明文件。CSS 同目录文件可以省略 `./`。`@/` 默认指向 src，可通过 alias 表中的 `"@"` 覆盖。`@assets/` 指向 assets.root，默认为 assets。自定义前缀支持 `ui/`、`@ui/`。别名与直接依赖同名时引用报错。
- 跨包时使用直接依赖的 Cargo 键。库的内部导入继续使用库自己的配置，调用者不能推断私有路径。路径使用正斜杠，显式写扩展名。绝对路径、越界路径和指向包外的符号链接会被拒绝。独立文件使用最近的 Cargo 包或入口目录，只有工程模式读取自定义配置。
- 脚本辅助模块支持静态具名与默认导入、函数与常量导出、嵌套导入。在 setup 中调用辅助函数，再用 ref 或 computed 向模板提供值。每次 setup 按规范路径去重，循环报错。无导出的副作用脚本保留共享 setup 作用域。支持可擦除类型标注和接口，不执行类型检查，不提供完整 ESM、npm 搜索、命名空间导入、动态加载或循环模块语义。
- setup 的 CSS 副作用导入先于样式块全局生效。需要局部样式时在 scoped 块中导入。图片可用 `<img src="kit/mark.svg" alt="Mark" />`。动态图片仅查询构建时收集的同目录文件、别名目录、资源目录和直接依赖公开的图片。URL 仍由图片加载器处理。

## 使用说明

在组件库的 Cargo.toml 中按名称导出 CSS 文件。依赖方用 Cargo 依赖别名访问。

```toml
[package.metadata.ruvue.styles]
"theme.css" = "src/theme.css"
```

```vue
<style>
@import "kit/theme.css";
:root { --accent: #117755; }
</style>
<style scoped>
button { height: 32px; }
.toolbar .action:hover { background: var(--accent, #334455); }
</style>
```

- 同一组件允许多个样式块。无 scoped 的样式全局生效。src 或带引号的 @import 保留调用方作用域。导入必须放在普通规则前并以分号结束。禁止网络加载、越界路径和循环。独立文件以最近 Cargo 包为界，找不到包时以组件目录为界。
- 元素默认值先应用。按类和状态数量、元素数量、源码顺序依次比较，同等重要性下内联样式优先。作用域不增加权重。子组件和调用方共享单根节点，同权重时调用方胜出。插槽保留声明方作用域。
- 支持静态 style、字符串、对象和数组绑定。动态类名从当前组件的样式规则中选择，每节点最多八个局部条件。对象键须静态可知。可枚举的字面量和条件分支可使用 CSS Lite 声明，包括自定义属性。运行时字符串限于[动态属性子集](css-scope.zh-CN.md)，不支持任意动态样式表。用 null 移除绑定后恢复下层值。
- 自定义属性在声明节点求值后继承。缺失或循环值可由 var() 回退，实际使用时无回退则报错。
- 运行 `ruvue context` 检查传递文件。参见[包示例](../examples/source-packages/reader/src/App.rv)和[级联用例](../tools/fixtures/cascade/App.rv)。按[浏览器环境](css-parity.zh-CN.md)运行 `python tools/cascade-parity.py --cli ruvue`，对比两种引擎、两种主题、两档缩放及四个状态。每个状态保留五帧参考图和差异图。

## 作用域与样式层

```vue
<style scoped>
@layer defaults, application;
@import "./base.css" layer(defaults);
@layer application {
  .toolbar :deep(.title) { font-weight: 600; }
  :global(.notice) { color: #0066aa !important; }
}
</style>
```

- 仅在 scoped 中使用。末尾的 `:deep()` 从本地前缀进入严格后代，无前缀时需要一个属于当前作用域的祖先。`:global()` 占一个完整选择器分支。每个函数只能写一个选择器，不允许嵌套。
- 具名层支持预声明、重复打开、点分名称、嵌套以及具名导入。层顺序由组件图展开后的首次出现决定。普通声明后层优先，层内直属规则排在子层之后，无层规则优先于具名层。重要声明反转上述顺序。重要内联声明优先于重要样式表声明。不支持匿名层和 revert 系列操作。
- 在样式表或静态内联声明中使用 `!important`。运行时标量绑定按普通级别处理，切换状态时保护当前变体的重要属性。重要性不随值继承。
- 每个编译线程按完整源码及字节偏移缓存语法，最多 128 项、1 MiB 源码及 8192 条规则和声明。每次仍解析文件路径并读取文件，新进程冷启动。单次展开中每个组件模块只编译一次，各实例独立绑定。先确定层顺序，再保留同一作用域、同层重复导入规则的最后一次出现。每次构建仍遍历组件图并生成文档。

## 字体预设验收

[独立示例](../examples/typography/App.rv)由一个 TypeLine 模板统一处理布局和插槽。17 个薄封装绑定预设类，index.ts 保留具名导出。类型化变体会改变具名导入契约，单纯重导出别名无法绑定不同默认类。薄封装复用现有语法和根节点透传，不增加布局盒。实例可通过 text-align 与 white-space 调整对齐和换行。[One.rv](../examples/typography/One.rv) 验证只引用一个预设。[Overrides.rv](../examples/typography/Overrides.rv) 在双引擎及两档缩放下验证换行、禁止换行、右对齐和相邻实例隔离。

参见[命令及性能表](stylesheets.md#typography-verification)。本地路径、打包和临时 Git 依赖，分别搭配两种引擎和两种宿主，12 组全部通过，包含重要声明失效后恢复动态宽度。

五轮新旧交替测试使用相同输入，每进程每入口首次编译后再测 30 次。计时包含开发 IR 序列化，不含 Cargo 和启动宿主。完整示例中位数从 65.616 降至 37.743 毫秒，单预设中位数从 4.863 降至 4.771 毫秒，单预设 P95 从 5.081 升至 5.537 毫秒。相同输入下 IR 字节数不变。最终分层示例的单预设和全部预设分别为 36,330 和 123,232 字节。连续 30 次修改首个字号，编译 P50 为 38.906 毫秒，P95 为 40.892 毫秒。每次只重解析一份 CSS，其余 480 次兄弟样式比较一致，缓存源码从 1,624 增至 39,364 字节。此项只验证输出及语法复用，未计数子树执行次数。

原有级联对照 32/32 整图一致。字体示例每状态保留 5 张稳定的 Chrome 参考图。两种引擎合计 136 个初始文字框、408 项样式断言全部匹配。整图仅 6/24 完全一致。两个引擎的差异像素数相同，按初始、选中、恢复排列。

| 主题 | 1× | 2× |
| --- | --- | --- |
| 浅色 | 0 / 0 / 0 | 3315 / 3315 / 3315 |
| 深色 | 474 / 474 / 474 | 4741 / 4685 / 4741 |

将相同计算值直接用于原生基础标签，初始和恢复状态与预设版 16 次对比均无差异。浅色 2× 差异集中于 Display，深色 1× 最大通道差为 1。任一像素不同仍返回失败，证据保留在 `target/typography`。
