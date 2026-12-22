# 统一模块与公开接口

[原生桥接](native-bridge.zh-CN.md)

[English](modules.md) · [路径解析](stylesheets.zh-CN.md) · [Cargo 构建](cargo-apps.zh-CN.md)

包内按声明文件的相对路径或别名导入，跨包按直接 Cargo 依赖的本地名称访问公开接口。公开一个符号不会自动开放整个文件。

## 库入口

保留 Cargo target 和 `[package.metadata.ruvue]`。无根索引的应用可省略指向 `src/App.rv` 的 entry，库可省略指向 `src/index.ts` 的 exports。兼有应用和库时显式设置二者。库继续使用 [的 Cargo 配置](cargo-apps.zh-CN.md)，包括唯一 links 值、导出构建脚本与生成文件的 include。库内的 Rust 适配模块使用该库自己的依赖编译。

```toml
[package.metadata.ruvue]
modules = { options = "src/options.ts" }

[package.metadata.ruvue.styles]
"theme.css" = "src/theme.css"
```

```ts
// src/index.ts
export { default as Greeting } from "./Greeting.rv"
export { label } from "./labels.ts"
export { twice } from "base"
```

```ts
// src/options.ts
export { initial } from "./options.rs"
```

静态索引支持具名转出和组件默认导出的重命名。组件名以大写字母开头。禁止星号转出、重名、初始化代码及转出未声明的依赖。每次跨包转出都按当前包自己的直接依赖解析。使用者可以导入 kit/options，不能直接读取 kit/src/options.rs，也不能借此导入间接依赖 base。的 scripts 子路径会公开整个脚本模块，需要限制到部分符号时请使用索引。公开边界只限制导入，资源目录中的文件可能被打包，原生代码拥有宿主进程权限。

## 接入普通 Rust 库

[示例应用](../examples/source-packages/reader) 直接依赖 itoa，仅在应用内编写所需适配函数。

```toml
[dependencies]
itoa = "1"
```

```rust
// src/format.rs
#[ruvue::export]
pub fn decimal(value: i32) -> String {
    itoa::Buffer::new().format(value).to_owned()
}
```

```vue
<script setup lang="ts">
import { Greeting as Message, twice, label } from "kit"
import { initial } from "kit/options"
import { decimal } from "./format.rs"
import "kit/theme.css"

const result = ref<string>(label(decimal(twice(initial()))))
</script>
<template>
    <window>
        <Message />
        <text>{{ result }}</text>
    </window>
</template>
```

编译器处理导入文件中的标记，不要再用 mod 声明同一个文件。支持安全、同步、具体类型的公开自由函数。参数及返回值支持 String、bool、i8/i16/i32、u8/u16/u32、f32/f64 和元组。单元返回值映射为 undefined，Result 的可显示错误转换为 JS 异常。参数与结果通过 JSON 在标量接口上传递，请使用有限数值。异步函数、上下文注入与对象句柄见[原生桥接](native-bridge.zh-CN.md)。其他借用和泛型需转换为具体的自有类型。耗时调用会阻塞脚本线程。

仅注册实际导入的函数，在脚本线程执行 setup 前完成。含 Rust 模块的应用使用编译宿主，强制共享模式会报错。CLI 按 Cargo 解析出的直接依赖名称和特性生成宿主。使用私有注册表、patch 或平台条件依赖时优先采用原生 Cargo 构建。适配模块采用单文件，多文件逻辑放在普通 Rust 库中。

## 查询和验证

```sh
cd examples/source-packages/reader
ruvue exports kit --json
ruvue check
ruvue test --engine quickjs
ruvue test --engine v8
cargo check --locked
```

CLI 提供公开导入写法、组件属性和事件、可提取的脚本声明、Rust 签名及公开资源名称。查询不会执行索引。应用包含 Rust 模块时，check 会编译宿主。示例验证嵌套组件及 Result 42。反例覆盖同文件私有函数、未公开子路径、名称冲突、脚本循环及别名边界。双引擎验证异常、元组和 Rust 源码变更。
