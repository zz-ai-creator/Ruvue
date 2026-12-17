# Slint 1.19.1 compilation probes

English · [Chinese (Simplified)](slint-probes.zh-CN.md)

Return to the [capability matrix](slint-capabilities.md). Use slint-build 1.19.1 and edition 1.19 with experimental features disabled. Nineteen probes passed and eleven were rejected as expected. Check each diagnostic independently. A toolchain failure does not count as an expected rejection.

## Reproduction

Create an empty Cargo library and add the following dependency to Cargo.toml. Keep src/lib.rs empty to isolate code generation.

```toml
[build-dependencies]
slint-build = "=1.19.1"
```

Place build.rs at the project root.

```rust
fn main() {
    let config = slint_build::CompilerConfiguration::new().with_edition((1, 19));
    slint_build::compile_with_config("test.slint", config).unwrap();
}
```

Write one complete snippet at a time to test.slint and run `cargo check`. After creating the lockfile, use `cargo check --locked --offline`. Verify A01 first. These probes cover parsing, semantics and generation. They do not compile the generated module or verify runtime behavior.

The introductory example uses native Text and standard Button. A01–A30 test Slint semantics independently of the Ruvue library selection.

## A01

Pass.

```slint
export component Example inherits Window {
    in property <int> n: 1; out property <int> result: n * 2;
}
```

## A02

Reject. A component cannot assign its own input.

```slint
export component Example inherits Window {
    in property <int> n; callback go(); go => { n = 1; }
}
```

## A03

Pass.

```slint
export component Example inherits Window {
    in-out property <int> a; property <int> b <=> a;
}
```

## A04

Reject. The linked types differ.

```slint
export component Example inherits Window {
    in-out property <int> a; property <float> b <=> a;
}
```

## A05

Pass.

```slint
export component Example inherits Window {
    property <int> a; property <int> b: a + 1; callback go(); go => { b = 7; }
}
```

## A06

Reject. The property bindings form a cycle.

```slint
export component Example inherits Window {
    property <int> a: b + 1; property <int> b: a + 1; Text { text: root.a; }
}
```

## A07

Reject. A binding invokes an impure callback.

```slint
export component Example inherits Window {
    callback read() -> int; out property <int> n: root.read();
}
```

## A08

Pass.

```slint
export component Example inherits Window {
    pure callback read() -> int; out property <int> n: root.read();
}
```

## A09

Reject. The names collide after hyphen and underscore normalization.

```slint
export component Example inherits Window {
    property <int> item-count; property <int> item_count;
}
```

## A10

Pass.

```slint
export component Example inherits Window {
    in property <bool> ok; VerticalLayout { if root.ok: Text { text: "OK"; } for v[i] in [1,2]: Text { text: v + i; } }
}
```

## A11

Pass.

```slint
export component Example inherits Window {
    @children
}
```

## A12

Reject. Named slots require the experimental named-slots switch.

```slint
export component Example inherits Window {
    slot header;
}
```

## A13

Pass.

```slint
export component Example inherits Window {
    FlexboxLayout { flex-wrap: wrap; spacing: 4px; Rectangle { layout-order: 2; } }
}
```

## A14

Pass.

```slint
export component Example inherits Window {
    HorizontalLayout { spacing: 4px; Rectangle { horizontal-stretch: 1; } }
}
```

## A15

Pass.

```slint
export component Example inherits Window {
    GridLayout { Rectangle { row: 0; col: 1; colspan: 2; } }
}
```

## A16

Pass.

```slint
export component Example inherits Window {
    Rectangle { width: 50%; height: 1rem; }
}
```

## A17

Reject. A bare number cannot initialize a length here.

```slint
export component Example inherits Window {
    Rectangle { width: 10; }
}
```

## A18

Pass.

```slint
export component Example inherits Window {
    in property <bool> selected; box := Rectangle { animate opacity { duration: 200ms; } } states [ active when root.selected: { box.opacity: 0.5; } ]
}
```

## A19

Reject. Rectangle has no backdrop-filter property.

```slint
export component Example inherits Window {
    Rectangle { backdrop-filter: blur(20px); }
}
```

## A20

Reject. Strings have no trim member.

```slint
export component Example inherits Window {
    in property <string> name; Text { text: root.name.trim(); }
}
```

## A21

Pass.

```slint
export component Example inherits Window {
    in-out property <string> name; TextInput { text <=> root.name; }
}
```

## A22

Reject. A two-way link would write to an input.

```slint
export component Example inherits Window {
    in property <string> name; TextInput { text <=> root.name; }
}
```

## A23

Pass.

```slint
export component Example inherits Window {
    property <int> n; changed n => { debug(n); } init => { n = 2; }
}
```

## A24

Pass.

```slint
export component Example inherits Window {
    VerticalLayout { if true: Rectangle { } for item in [1,2]: Text { text: item; } }
}
```

## A25

Pass.

```slint
export component Example inherits Window {
    in property <bool> active; Rectangle { visible: root.active; }
}
```

## A26

Pass.

```slint
export component Example inherits Window {
    Text { text: @tr("Hello"); accessible-role: text; }
}
```

## A27

Pass.

```slint
export component Example inherits Window {
    in-out property <int> n; callback add(int); add(value) => { n += value; }
}
```

## A28

Pass.

```slint
export component Example inherits Window {
    Rectangle { width: 20px; padding: 4px; }
}
```

## A29

Reject. Slint does not accept JS postfix increment.

```slint
export component Example inherits Window {
    property <int> n; callback reset(); reset => { n++; }
}
```

## A30

Pass.

```slint
export component Example inherits Window {
    property <float> x1: 1.5; out property <float> x2: Math.max(x1, 2);
}
```
