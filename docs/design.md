# Ruvue design principles

English · [Chinese (Simplified)](design.zh-CN.md)

Ruvue defines native UI semantics for components, layout, properties, interaction and lifecycle. Vue-style templates and CSS Lite describe statically compiled UI. JavaScript executes user logic.

Application requirements determine scope, priorities and acceptance criteria. Specify observable behavior first, prefer standard CSS and Vue semantics, then choose a Ruvis implementation. Document missing engine capabilities and diagnose unsupported inputs while preserving the intended semantics. The Slint backend is frozen for build maintenance and regression coverage only. Its features, limitations, performance and compatibility have no role in future design or acceptance decisions.

[M8 compiler boundary](m8.md) · [M9 Ruvis integration](m9.md) · [M10 adoption criteria](m10.md)

## Engine and framework ownership

Ruvue owns single-file components, Vue-style templates, CSS Lite, static UI compilation, modules, diagnostics, CLI, engine selection and reactive script synchronization. A UI backend translates that description for its target engine.

Ruvis is a standalone Rust native UI engine. It owns windows, retained nodes, live properties, layout, fonts, drawing, events, IME, accessibility, animation and damage tracking. Software and GPU rendering choices belong to Ruvis. Focus, pressed feedback, editing and scrolling run on the UI thread without waiting for JS.

The `ruvue-backend-ruvis` adapter checks imports and component contracts independently and emits Rust for script-free windows. A later stage will implement UiHost and map state slots and events to Ruvis handles through the public Rust API. Dependencies point toward Ruvis. Rust applications can use it without Ruvue, Ruvex or Rufluent.

## Specify observable behavior

Define types, access, timing, layout results and failure cases before choosing syntax. Use familiar Vue or CSS forms where they fit. Isolate platform extensions and imported native components. Reject unsupported constructs at the source location. The [Slint capability matrix](specification/slint-capabilities.md) remains a regression baseline. Future language capabilities can extend beyond a single toolkit.

Keep the compiler and runtime cores in pure Rust. Select the UI backend, script engine and renderer independently. Ruvis will evaluate software rendering first. Add GPU support when measurements justify it. Rufluent remains a separate optional library.

## References and optimization

Script uses .value to separate references from reads and writes. Value positions in templates unwrap top-level references. A compiler optimization must preserve identity, permissions, evaluation count, ordering and effects. Preserve reference semantics when passing a handle across a boundary unless value semantics are provably equivalent.

Portable UI expressions follow Ruvue rules. Slint extensions follow their target contracts. Script code follows the selected engine's supported JS semantics. Precision, range, string conversion and side effects can differ. Reject code outside the native contract in a native-only build.

## Build and runtime roles

```text
.ruvue
  template -> component tree, directives, events
  style    -> selectors, layout, theme tokens
  script   -> declarations, types, permissions, dependencies
                      |
             validated UI representation
               |                     |
        UI backend            optional host bindings
               |                     |
           native UI          selected script engine
```

The Rust toolchain owns template semantics, CSS mapping, checked representations, diagnostics and code generation. Reuse mature parsers where appropriate. Oxc parses script setup. The Vue compiler can provide comparison data. Normal builds do not require Node.js.

| Layer | Responsibility |
| --- | --- |
| Ruvue compiler | Resolve components, properties, event signatures and bindings. Emit the typed UI representation and describe required links. |
| Slint backend | Generate target code and host bindings. Evaluate native dependencies, lay out and render elements, handle input, animate and instantiate conditional and repeated elements. |
| Ruvue host | Select and instantiate an engine, bind UI values and callbacks, coordinate the UI thread and dispose of instances. |
| Engine adapter | Translate engine-specific values, errors and callback handles at the host boundary. Keep each optional dependency isolated. |
| Application and libraries | Provide business modules, resource ownership and platform services through explicit interfaces. |

The [M7 execution model](m7.md) compiles UI to Slint and runs all user scripts on a worker. QuickJS is the default for scripts. Select V8 with `--engine v8` or `runtime.engine`. Script-free applications use a native host.

## CLI and project discovery

[Implementation and acceptance for M3-1 through M3-9](cli.md)

Optimize for correct first edits by AI coding tools. Measure first-pass correctness, elapsed time, context size and rework. Default to .ruvue and accept .vue with the same grammar and diagnostics. Expose entry points, component contracts, themes, language limits and verification commands through a compact CLI with versioned JSON. Keep details available on demand. Verify layouts, screenshots and interactions without opening desktop windows. No platform skills, editor plugins or model-specific adapters are required.

## Native concepts and library boundaries

Represent visual and nonvisual Slint elements with template tags. Preserve the native contracts for properties, callbacks and methods. A Timer uses running, interval and triggered, with Slint owning its lifetime. Use CSS Lite for presentation and Script for state and handlers. Beyond core declarations the compiler must never inject helpers that imply a Vue, JavaScript host or third-party library dependency. Future convenience APIs such as timer wrappers require explicit standard library imports. Document each mapping, timing contract, diagnostic and acceptance case. Report unsupported mappings at their source location.

## Static compilation boundary

Static compilation generates dependencies, layout and callbacks at build time. Inputs and model changes still update the native UI at runtime. The [capability matrix](specification/slint-capabilities.md) identifies candidates. Static contract [1.0](static-v1.md) is frozen.

### Execution and state ownership

In Settings, Slint binds the editor to username and controls the Reset button using the resulting state. The script worker evaluates dirty and runs reset. The host transfers updates in batches. All setup functions and computed expressions stay in JavaScript regardless of complexity. Template references to native methods remain in Slint. See [M7](m7.md) for supported interfaces and tests.

## Native integration

The host selects a backend explicitly. An adapter registers application modules through the chosen engine's embedding API. Ruvue maintains the QuickJS adapter. Dynamic TypeScript transformation remains deferred.

For a synchronous module call, validate the arguments, invoke the Rust function, convert its return value or exception and update the relevant UI state. Keep application modules independently testable without a window. Component code should not depend on VM object layouts.

- Dispatch expensive work to worker threads. Deliver completion on the correct script thread and post UI mutations to the event loop.
- Give subscriptions, pending work and resource handles explicit owners. Prevent stale callbacks after unmount, report errors and make repeated disposal safe.
- Ruvue coordinates native view bounds, input, visibility and teardown. A renderer owns frame data. Validate GPU sharing and composition per Slint backend.
- Compare synchronous arguments, results and errors across future adapters. Exercise success, failure, repeated release and late completion for asynchronous resources.

## Freeze criteria

1. Classify every matrix entry as supported, pending, delegated or explicitly deferred. Separate native feasibility from verified compiler behavior.
2. For each included capability, record a positive case, generated result, negative case and expected diagnostic. Compare types, permissions, update order, layout, models and events against handwritten Slint.
3. Run the [regression suite](workspace.md) and the [interaction checklist](reactivity.md#interaction-checklist). Confirm the native build has no JS engine dependency. Independent engine availability is not a prerequisite.
4. Resolve or document all outstanding items. Publish versions, coverage, limitations and evidence before freezing. Continue bug fixes, tools, diagnostics and optimization afterward. Review new semantics for compatibility and scope before adding them.
