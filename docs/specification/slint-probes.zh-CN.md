# Slint 1.19.1 编译样例

[English](slint-probes.md) · 简体中文

返回[能力映射矩阵](slint-capabilities.zh-CN.md)。使用 slint-build 1.19.1，edition 1.19，未开启实验特性。**19 例通过，11 例按预期拒绝**。每例独立编译。拒绝用例需要核对具体原因，不能把工具链或依赖失败记为通过。

## 复测步骤

在独立的空 Cargo 库项目中，将以下依赖加入 Cargo.toml。保持 src/lib.rs 为空，便于单独检验 Slint 到 Rust 的生成步骤。

```toml
[build-dependencies]
slint-build = "=1.19.1"
```

在项目根目录放入 build.rs。

```rust
fn main() {
    let config = slint_build::CompilerConfiguration::new().with_edition((1, 19));
    slint_build::compile_with_config("test.slint", config).unwrap();
}
```

每次把一段完整代码写入 test.slint，运行 `cargo check`。首次生成锁文件后可使用 `cargo check --locked --offline`。先跑 A01 确认工具链可用。此检查覆盖 Slint 解析、语义检查和代码生成，不编译生成的 Rust 模块，也不验证运行期行为。

矩阵开头的示例现使用内建 Text 和标准 Button。下列 A01–A30 只验证 Slint 语义，与 Ruvue 的默认组件库选择无关。

## A01

通过。

```slint
export component Example inherits Window {
    in property <int> n: 1; out property <int> result: n * 2;
}
```

## A02

拒绝。组件内写入 in 属性。

```slint
export component Example inherits Window {
    in property <int> n; callback go(); go => { n = 1; }
}
```

## A03

通过。

```slint
export component Example inherits Window {
    in-out property <int> a; property <int> b <=> a;
}
```

## A04

拒绝。双向链接两端类型不同。

```slint
export component Example inherits Window {
    in-out property <int> a; property <float> b <=> a;
}
```

## A05

通过。

```slint
export component Example inherits Window {
    property <int> a; property <int> b: a + 1; callback go(); go => { b = 7; }
}
```

## A06

拒绝。检测到属性绑定环。

```slint
export component Example inherits Window {
    property <int> a: b + 1; property <int> b: a + 1; Text { text: root.a; }
}
```

## A07

拒绝。属性绑定调用非纯回调。

```slint
export component Example inherits Window {
    callback read() -> int; out property <int> n: root.read();
}
```

## A08

通过。

```slint
export component Example inherits Window {
    pure callback read() -> int; out property <int> n: root.read();
}
```

## A09

拒绝。连字符与下划线规范化后重名。

```slint
export component Example inherits Window {
    property <int> item-count; property <int> item_count;
}
```

## A10

通过。

```slint
export component Example inherits Window {
    in property <bool> ok; VerticalLayout { if root.ok: Text { text: "OK"; } for v[i] in [1,2]: Text { text: v + i; } }
}
```

## A11

通过。

```slint
export component Example inherits Window {
    @children
}
```

## A12

拒绝。命名插槽需要 named-slots 实验开关。

```slint
export component Example inherits Window {
    slot header;
}
```

## A13

通过。

```slint
export component Example inherits Window {
    FlexboxLayout { flex-wrap: wrap; spacing: 4px; Rectangle { layout-order: 2; } }
}
```

## A14

通过。

```slint
export component Example inherits Window {
    HorizontalLayout { spacing: 4px; Rectangle { horizontal-stretch: 1; } }
}
```

## A15

通过。

```slint
export component Example inherits Window {
    GridLayout { Rectangle { row: 0; col: 1; colspan: 2; } }
}
```

## A16

通过。

```slint
export component Example inherits Window {
    Rectangle { width: 50%; height: 1rem; }
}
```

## A17

拒绝。无单位的数字不能直接赋给长度。

```slint
export component Example inherits Window {
    Rectangle { width: 10; }
}
```

## A18

通过。

```slint
export component Example inherits Window {
    in property <bool> selected; box := Rectangle { animate opacity { duration: 200ms; } } states [ active when root.selected: { box.opacity: 0.5; } ]
}
```

## A19

拒绝。Rectangle 没有 backdrop-filter 属性。

```slint
export component Example inherits Window {
    Rectangle { backdrop-filter: blur(20px); }
}
```

## A20

拒绝。字符串没有 trim 成员。

```slint
export component Example inherits Window {
    in property <string> name; Text { text: root.name.trim(); }
}
```

## A21

通过。

```slint
export component Example inherits Window {
    in-out property <string> name; TextInput { text <=> root.name; }
}
```

## A22

拒绝。双向链接尝试写入 in 属性。

```slint
export component Example inherits Window {
    in property <string> name; TextInput { text <=> root.name; }
}
```

## A23

通过。

```slint
export component Example inherits Window {
    property <int> n; changed n => { debug(n); } init => { n = 2; }
}
```

## A24

通过。

```slint
export component Example inherits Window {
    VerticalLayout { if true: Rectangle { } for item in [1,2]: Text { text: item; } }
}
```

## A25

通过。

```slint
export component Example inherits Window {
    in property <bool> active; Rectangle { visible: root.active; }
}
```

## A26

通过。

```slint
export component Example inherits Window {
    Text { text: @tr("Hello"); accessible-role: text; }
}
```

## A27

通过。

```slint
export component Example inherits Window {
    in-out property <int> n; callback add(int); add(value) => { n += value; }
}
```

## A28

通过。

```slint
export component Example inherits Window {
    Rectangle { width: 20px; padding: 4px; }
}
```

## A29

拒绝。不接受 JS 后缀自增语法。

```slint
export component Example inherits Window {
    property <int> n; callback reset(); reset => { n++; }
}
```

## A30

通过。

```slint
export component Example inherits Window {
    property <float> x1: 1.5; out property <float> x2: Math.max(x1, 2);
}
```
