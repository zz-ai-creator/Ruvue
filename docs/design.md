# Ruvue design principles

English · [Chinese (Simplified)](design.zh-CN.md)

Ruvue describes native applications with Vue-style components, a restricted script language and CSS Lite. Slint defines the available UI semantics. Consult the [language guide](language.md) for syntax, [compiler guide](m1.md) for the build path and [static contract](static-v1.md) for status.

## Map from Slint capabilities

Start with a concrete Slint feature and its observable behavior. Choose a familiar Vue or CSS form when it expresses that feature faithfully. Document restricted forms such as single-axis flex. When Slint offers a distinct capability, use a clearly named extension such as output or horizontal-stretch. An imported native component can cover a feature that lacks a shorthand.

Reject unsupported constructs at their source location and suggest an available alternative. Never discard a property or silently approximate a behavior. Vue comparisons help identify surprises. Acceptance follows the documented Ruvue contract and the pinned Slint edition.

## References and optimization

Script uses .value to separate references from reads and writes. Value positions in templates unwrap top-level references. A compiler optimization must preserve identity, permissions, evaluation count, ordering and effects. Preserve reference semantics when passing a handle across a boundary unless value semantics are provably equivalent.

Native UI expressions follow Slint rules. Script code follows the selected engine's supported JS semantics. Precision, range, string conversion and side effects can differ. Reject code outside the native contract in a native-only build.

## Build and runtime roles

```text
.ruvue
  template -> component tree, directives, events
  style    -> selectors, layout, theme tokens
  script   -> declarations, types, permissions, dependencies
                      |
             validated UI representation
               |                     |
        generated Slint       optional host bindings
               |                     |
           native UI          selected script engine
```

The Rust toolchain owns template semantics, CSS mapping, checked representations, diagnostics and code generation. Reuse mature parsers where appropriate. Oxc and cssparser remain candidates. The Vue compiler can provide comparison data. Normal builds do not require Node.js.

| Layer | Responsibility |
| --- | --- |
| Ruvue compiler | Resolve components, properties, event signatures and bindings. Generate native code and describe any required bridge. |
| Slint | Evaluate native dependencies, lay out and render elements, handle input, animate and instantiate conditional and repeated elements. |
| Ruvue host | Select and instantiate an engine, bind UI values and callbacks, coordinate the UI thread and dispose of instances. |
| Engine adapter | Translate engine-specific values, errors and callback handles at the host boundary. Keep each optional dependency isolated. |
| Application and libraries | Provide business modules, resource ownership and platform services through explicit interfaces. |

Native builds are the default. Select the [M4 QuickJS host](m4.md) with `--engine quickjs` or `runtime.engine` for dynamic logic.

## CLI and project discovery

[Implementation and acceptance for M3-1 through M3-9](cli.md)

Optimize for correct first edits by AI coding tools. Measure first-pass correctness, elapsed time, context size and rework. Default to .ruvue and accept .vue with the same grammar and diagnostics. Expose entry points, component contracts, themes, language limits and verification commands through a compact CLI with versioned JSON. Keep details available on demand. Verify layouts, screenshots and interactions without opening desktop windows. No platform skills, editor plugins or model-specific adapters are required.

## Native concepts and library boundaries

Represent visual and nonvisual Slint elements with template tags. Preserve the native contracts for properties, callbacks and methods. A Timer uses running, interval and triggered, with Slint owning its lifetime. Use CSS Lite for presentation and Script for state and handlers. Beyond core declarations the compiler must never inject helpers that imply a Vue, JavaScript host or third-party library dependency. Future convenience APIs such as timer wrappers require explicit standard library imports. Document each mapping, timing contract, diagnostic and acceptance case. Report unsupported mappings at their source location.

## Static compilation boundary

Static compilation generates dependencies, layout and callbacks at build time. Inputs and model changes still update the native UI at runtime. The [capability matrix](specification/slint-capabilities.md) identifies candidates. Static contract [1.0](static-v1.md) is frozen.

| Area | Included | Outside the current contract |
| --- | --- | --- |
| Templates and styles | Interfaces, slots, layout constraints, theme bindings and visual properties | Browser layout, DOM and runtime CSS evaluation |
| State | Typed input, output, model and private state, pure computed properties and verified links | Hidden coercion, effects in pure expressions and general JS evaluation |
| Conditions and lists | Native conditionals, repeated models, verified row access and notifications | General objects, array methods, business rules for sorting or filtering |
| Actions | Native callbacks, checked payloads, [synchronous actions and scalar results](native-ui.md), event forwarding | Arbitrary calls, recursion, networking and asynchronous work |

Typed rows support read-only field access. The host owns model mutations. See [current reactive behavior](reactivity.md).

### Execution and state ownership

Use declaration contracts to select execution semantics. Slint executes native actions. In hybrid mode, send an ordinary business function to the selected engine as a whole. Adding a line or changing an optimization must never silently change its execution engine. Resolve ambiguous syntax explicitly before enabling mixed execution.

In Settings, Slint links the editor to username, compares the current values and drives the Reset button. The existing reset action only assigns native defaults. A future asynchronous save belongs to the selected script engine. The host would deliver its result on the UI thread. Give each value one authoritative owner and propagate changes without feedback loops.

Without an appropriate engine, reject unsupported logic with the source file, location, reason and available alternatives. Applications using only native features must remain buildable without a JS engine.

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
