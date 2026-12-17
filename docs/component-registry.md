# Slint component registry

English · [Chinese (Simplified)](component-registry.zh-CN.md)

The compiler reads public Slint interfaces from the pinned compiler registry. It discovers exported components, inheritance, properties, enum choices, callback signatures and child insertion points. Inspect the exact version you build against.

```powershell
cargo build --locked
./target/debug/ruvue.exe list
./target/debug/ruvue.exe inspect Text
./target/debug/ruvue.exe inspect Button
./target/debug/ruvue.exe emit examples/hello-world/App.ruvue
```

Omit the executable suffix on Unix. Built-ins such as Window, Text and GridLayout need no import. Button, LineEdit, Switch and other standard controls share one generated import from `std-widgets.slint`.

## Optional libraries

```powershell
./target/debug/ruvue.exe inspect Kit.Panel --lib Kit=examples/registry/vendor/index.slint
./target/debug/ruvue.exe run examples/registry/RegistryDemo.ruvue --lib Kit=examples/registry/vendor/index.slint
```

Register each external library explicitly.

Repeat `--lib [Prefix=]PATH` to register an entry file or directory. Prefer a stable entry that re-exports the public API. A prefix starts with an ASCII letter and contains letters or digits. Qualify conflicting components rather than relying on load order. In [the mixed example](../examples/registry/RegistryDemo.ruvue), `Kit.Panel` refers to the exported Panel in the vendor library. Internal dependencies, enums and globals do not become template tags.

## Interface checks

| Interface | Behavior |
| --- | --- |
| String, bool, int, float | Quoted literals and checked scalar bindings. Use true or false for booleans. |
| Length, physical length, percent, duration, angle | Supply the target unit, such as px, rem, phx, %, ms, s, deg, rad or turn. |
| Color and brush | Hex values and a restricted set of theme bindings in [CSS Lite](css-lite.md). |
| Enum | Check the public choices using inspect. Hyphens and underscores normalize to the same Slint spelling. |
| Image | Resolve a local path relative to its declaring template. |
| Output, in-out | Read scalar outputs through a template ref. Two-way binding requires a writable in-out scalar of the same type. |
| Callback | Use the exported name or a documented alias. The [event rules](reactivity.md#events) check argument types and order. |

A default insertion point permits child elements. Some contextual tags require a specific parent. Successful registration alone does not guarantee that resources, host services and layout requirements are met. Run the [native tests](workspace.md) against the actual library. Registry access stays in [registry.rs](../crates/ruvue-backend-slint/src/registry.rs).
