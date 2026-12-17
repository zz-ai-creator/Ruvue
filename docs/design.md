# Ruvue design principles

English · [Chinese (Simplified)](design.zh-CN.md)

Ruvue defines native UI semantics for components, layout, properties, interaction and lifecycle. Vue-style templates and CSS Lite describe statically compiled UI. JavaScript executes user logic.

Application requirements determine scope, priorities and acceptance criteria. Specify observable behavior first, prefer standard CSS and Vue semantics, then choose a Ruvis implementation. Document missing engine capabilities and diagnose unsupported inputs while preserving the intended semantics. The Slint backend is frozen for build maintenance and regression coverage only. Its features, limitations, performance and compatibility have no role in future design or acceptance decisions.

[M8 compiler boundary](m8.md) · [M9 Ruvis integration](m9.md) · [M10 component architecture and adoption](m10.md)

[Interaction and automation protocol](automation.md)

## Long-term language design

1. Start with Vue 3 syntax and observable behavior for templates, component contracts, reactivity and lifecycle. Reuse an existing form whenever it expresses the requirement. Check defaults, ownership, timing, errors and cleanup before describing compatibility.
2. Prefer standard CSS property names, values, units, inheritance and cascade. CSS Lite may implement a subset. Document unsupported cases and diagnose them at the source. A familiar name should carry its familiar meaning.
3. Design controls around native behavior, accessibility and established component libraries. Use Fluent UI React v9 as the Rufluent reference. Agree on the implementation layer for a demonstrated gap before adding an extension.
4. Keep native architecture independent. Ruvue compiles UI and coordinates bindings. Ruvis owns rendering and native interaction. The selected JS worker runs user logic. Expose host services through explicit modules. Vue syntax implies no dependency on Vue, a browser or a DOM.
5. Favor predictable code for authors and coding tools. Give each feature one recommended spelling, a runnable example, CLI capability information and an actionable diagnostic. Justify new syntax with a use case that existing forms cannot cover.

See the [Vue 3 and CSS audit](syntax-audit.md) for proposed changes and the [language guide](language.md) for current behavior.

### Web alignment

For supported CSS Lite semantics, target standard CSS under equivalent conditions. Explicitly match box sizing, layout, fonts, direction and theme in one shared fixture. Compare computed values, geometry, pixels and interaction. Record browser defaults, platform fonts and system menus separately. Native container defaults remain documented language choices.

Investigate common causes even within tolerance. Fix property handling, cascade, inheritance and bindings in Ruvue. Fix layout, pixel snapping, drawing and native input in Ruvis. Keep component structure, tokens and component-specific behavior in the library. Avoid per-control offsets or refreshed baselines that conceal differences. Add cases to the [shared CSS regression](css-parity.md) or the responsible layer's tests.

## Engine and framework ownership

Ruvue owns single-file components, Vue-style templates, CSS Lite, static UI compilation, modules, diagnostics, CLI, engine selection and reactive script synchronization. A UI backend translates that description for its target engine.

Ruvis is a standalone Rust native UI engine. It owns windows, retained nodes, live properties, layout, fonts, drawing, events, IME, accessibility, animation and damage tracking. Software and GPU rendering choices belong to Ruvis. Focus, pressed feedback, editing and scrolling run on the UI thread without waiting for JS.

The Ruvis adapter resolves component contracts, emits native views and maps state and events to Ruvis handles.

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
| Ruvis | Layout, drawing, input, focus, animation and native clocks |
| Ruvue host | Select and instantiate an engine, bind UI values and callbacks, coordinate the UI thread and dispose of instances. |
| Engine adapter | Translate engine-specific values, errors and callback handles at the host boundary. Keep each optional dependency isolated. |
| Application and libraries | Provide business modules, resource ownership and platform services through explicit interfaces. |

QuickJS or V8 runs user logic on a worker. Script-free applications run natively.

## CLI and project discovery

[Implementation and acceptance for M3-1 through M3-9](cli.md)

Optimize for correct first edits by AI coding tools. Measure first-pass correctness, elapsed time, context size and rework. Default to .ruvue and accept .vue with the same grammar and diagnostics. Expose entry points, component contracts, themes, language limits and verification commands through a compact CLI with versioned JSON. Keep details available on demand. Verify layouts, screenshots and interactions without opening desktop windows. No platform skills, editor plugins or model-specific adapters are required.

## Native concepts and library boundaries

Templates describe native views. Ruvue defines component contracts. Use CSS Lite for layout, props, events and models for interaction, and script functions for application logic. Import host services explicitly. For example, import timers from `ruvue/timers`. Ruvis schedules deadlines, the JS worker executes callbacks and unmounting cancels pending work. [Ruvue language and components](language.md)

## Static compilation boundary

Static compilation determines structure, bindings and styles. Runtime changes update retained native views.

### Execution and state ownership

Ruvis owns editing and composition in Settings. Ruvue writes committed text to the model. Script computes derived state.

## Native integration

The host selects a backend explicitly. An adapter registers application modules through the chosen engine's embedding API. Ruvue maintains the QuickJS adapter. Dynamic TypeScript transformation remains deferred.

For a synchronous module call, validate the arguments, invoke the Rust function, convert its return value or exception and update the relevant UI state. Keep application modules independently testable without a window. Component code should not depend on VM object layouts.

- Dispatch expensive work to worker threads. Deliver completion on the correct script thread and post UI mutations to the event loop.
- Give subscriptions, pending work and resource handles explicit owners. Prevent stale callbacks after unmount, report errors and make repeated disposal safe.
- Ruvue coordinates native view bounds, input, visibility and teardown. A renderer owns frame data. Validate GPU sharing and composition with Ruvis.
- Compare synchronous arguments, results and errors across future adapters. Exercise success, failure, repeated release and late completion for asynchronous resources.

## Freeze criteria

1. Classify every matrix entry as supported, pending, delegated or explicitly deferred. Separate native feasibility from verified compiler behavior.
2. For each included capability, record a positive case, generated result, negative case and expected diagnostic. Compare types, permissions, update order, layout, models and events against application requirements and the corresponding Ruvis scene.
3. Run the [regression suite](workspace.md) and the [interaction checklist](reactivity.md#interaction-checklist). Confirm the native build has no JS engine dependency. Independent engine availability is not a prerequisite.
4. Resolve or document all outstanding items. Publish versions, coverage, limitations and evidence before freezing. Continue bug fixes, tools, diagnostics and optimization afterward. Review new semantics for compatibility and scope before adding them.
