# Slint to Ruvue capability matrix

Static contract [1.0](../static-v1.md) is frozen.

English · [Chinese (Simplified)](slint-capabilities.zh-CN.md)

Baseline 2026-12-17. Slint 1.19.1, edition 1.19, experimental features off. Use the [design](../design.md), [language guide](../language.md), [current compiler](../m1.md), [reactivity guide](../reactivity.md) and [static contract](../static-v1.md) together. Each S identifier is stable. The linked [A probes](slint-probes.md) check Slint semantics independently of Ruvue support.

Stages indicate the earliest proposed verification point. M1 covers static UI, M2 covers typed native bindings and events, M3 covers the future engine host, and M4 covers additional component, model and style contracts. Native entries retain their Slint or platform paths. Experimental entries stay outside stable generation. Some features have landed earlier than their original stage.

## Example

Only Button needs a standard import in the following example.


```vue
<template>
  <Window title="Example">
    <div class="panel">
      <Text>Recording space</Text>
      <Button>OK</Button>
    </div>
  </Window>
</template>
<style scoped>
.panel { display: flex; flex-direction: column; gap: 8px; padding: 16px; }
</style>
```

```slint
import { Button } from "std-widgets.slint";
export component App inherits Window {
    title: "Example";
    VerticalLayout {
        spacing: 8px;
        padding: 16px;
        Text { text: "Recording space"; }
        Button { text: "OK"; }
    }
}
```

## 1. Files, components and scope

| ID | Stage | Slint reference | Ruvue mapping and acceptance criteria |
| --- | --- | --- | --- |
| S001 | M1 | [UTF-8 files](https://docs.slint.dev/latest/docs/slint/reference/language/source-files/) | Extract one template and optional script and style blocks. Preserve byte offsets for diagnostics.  |
| S002 | M1 | [Identifiers](https://docs.slint.dev/latest/docs/slint/reference/language/lexical-structure/) | Keep component case and reject collisions after Slint hyphen normalization. [A09](slint-probes.md#a09) |
| S003 | M1 | [Component inheritance](https://docs.slint.dev/latest/docs/slint/reference/language/file-structure/) | Separate application and child roots. Avoid wrappers that change layout.  |
| S004 | M1 | [Element IDs](https://docs.slint.dev/latest/docs/slint/reference/language/name-resolution/) | Resolve root, parent, local identifiers, template refs and loop scopes explicitly.  |
| S005 | M1 | [Imports and aliases](https://docs.slint.dev/latest/docs/slint/reference/language/imports/) | Resolve relative to the source. Check missing exports, conflicting aliases and movable output.  |
| S006 | M4 | [Exports and re-exports](https://docs.slint.dev/latest/docs/slint/reference/language/exports/) | Separate file visibility from instance permissions. Report import cycles.  |
| S007 | M4 | [Default children](https://docs.slint.dev/latest/docs/slint/reference/language/container-components/) | Map one default slot to @children. Verify scope, order and layout at the insertion point. [A11](slint-probes.md#a11) |
| S008 | Experimental | [Named slots](https://docs.slint.dev/latest/docs/slint/reference/language/container-components/) | Defer named distribution and forwarding until the experimental switch is supported. [A12](slint-probes.md#a12) |
| S009 | Experimental | [Interfaces](https://docs.slint.dev/latest/docs/slint/reference/language/file-structure/) | Avoid experimental interface generation. Use explicit component contracts.  |
| S010 | M1 | [Deprecation](https://docs.slint.dev/latest/docs/slint/reference/language/deprecation/) | Keep severity and original source locations for warnings.  |
| S011 | M4 | [Native entry points](https://docs.slint.dev/latest/docs/slint/reference/language/imports/) | Support registered Slint exports. Raw Slint blocks remain proposed.  |

## 2. Properties, bindings and lifecycle

| ID | Stage | Slint reference | Ruvue mapping and acceptance criteria |
| --- | --- | --- | --- |
| S012 | M2 | [Input property](https://docs.slint.dev/latest/docs/slint/reference/language/properties/) | input is read-only internally. Reject writes and links that would write back. [A02](slint-probes.md#a02) [A22](slint-probes.md#a22) |
| S013 | M2 | [Output property](https://docs.slint.dev/latest/docs/slint/reference/language/properties/) | output is writable internally. Parents can read but cannot assign it. [A01](slint-probes.md#a01) |
| S014 | M2 | [In-out property](https://docs.slint.dev/latest/docs/slint/reference/language/properties/) | model permits writes from both sides. Distinguish ordinary values from links. [A03](slint-probes.md#a03) |
| S015 | M2 | [Private property](https://docs.slint.dev/latest/docs/slint/reference/language/properties/) | Keep ref state local even when accessed through a script adapter.  |
| S016 | M2 | [One-way binding](https://docs.slint.dev/latest/docs/slint/reference/language/bindings/) | Track dependencies in computed properties and interpolation. Reject cycles. [A01](slint-probes.md#a01) [A06](slint-probes.md#a06) |
| S017 | M2 | [Assignment](https://docs.slint.dev/latest/docs/slint/reference/language/bindings/) | Writing may replace an existing binding. Avoid per-frame writes to computed properties. [A05](slint-probes.md#a05) |
| S018 | M2 | [Two-way links](https://docs.slint.dev/latest/docs/slint/reference/language/two-way-bindings/) | v-model requires compatible writable endpoints. No conversions inside a link. [A03](slint-probes.md#a03) [A04](slint-probes.md#a04) [A21](slint-probes.md#a21) [A22](slint-probes.md#a22) |
| S019 | M4 | [Field links](https://docs.slint.dev/latest/docs/slint/reference/language/two-way-bindings/) | Require writable fields and an assignable owner. Reject transient values.  |
| S020 | M3 | [Change notification](https://docs.slint.dev/latest/docs/slint/reference/language/callbacks/) | Check scheduling, coalescing and same-value updates before implementing watch. [A23](slint-probes.md#a23) |
| S021 | M2 | [Initialization](https://docs.slint.dev/latest/docs/slint/reference/language/callbacks/) | Separate creation, first display and mounting. [A23](slint-probes.md#a23) |
| S022 | M4 | [Globals](https://docs.slint.dev/latest/docs/slint/reference/language/globals/) | Check per-instance context and independent window themes.  |

## 3. Types and language boundaries

| ID | Stage | Slint reference | Ruvue mapping and acceptance criteria |
| --- | --- | --- | --- |
| S023 | M2 | [Static types](https://docs.slint.dev/latest/docs/slint/reference/property-types/) | Record inference, explicit types, defaults and direction. Reject ambiguous values.  |
| S024 | M2 | [Integer and float](https://docs.slint.dev/latest/docs/slint/reference/property-types/numeric-types/) | Check range, rounding, nonfinite values and precision at the engine boundary.  |
| S025 | M2 | [Boolean](https://docs.slint.dev/latest/docs/slint/reference/property-types/numeric-types/) | Require actual booleans in conditions and logical operations.  |
| S026 | M1 | [Lengths](https://docs.slint.dev/latest/docs/slint/reference/property-types/numeric-types/) | Distinguish px, phx and rem. Test scaling and font changes. [A16](slint-probes.md#a16) [A17](slint-probes.md#a17) |
| S027 | M1 | [Percentages](https://docs.slint.dev/latest/docs/slint/reference/property-types/numeric-types/) | Resolve percentages in the correct parent context. Check for geometry cycles. [A16](slint-probes.md#a16) |
| S028 | M4 | [Duration and angle](https://docs.slint.dev/latest/docs/slint/reference/property-types/numeric-types/) | Check time and angular units against destination types.  |
| S029 | M1 | [String interpolation](https://docs.slint.dev/latest/docs/slint/reference/property-types/strings/) | Preserve UTF-8, escaping, interpolation scope and text conversion. [A20](slint-probes.md#a20) |
| S030 | M1 | [Color and brush](https://docs.slint.dev/latest/docs/slint/reference/property-types/colors-and-brushes/) | Check alpha and channel order. Preserve gradients where a brush is required.  |
| S031 | M4 | [Gradients and color functions](https://docs.slint.dev/latest/docs/slint/reference/property-types/colors-and-brushes/) | Verify stops, direction, theme updates and operation semantics.  |
| S032 | M1 | [Images](https://docs.slint.dev/latest/docs/slint/reference/property-types/images/) | Resolve image URLs relative to the declaring file. Diagnose missing assets.  |
| S033 | M4 | [Structs and enums](https://docs.slint.dev/latest/docs/slint/reference/language/structs-and-enums/) | Require declared fields and valid variants at component boundaries.  |
| S034 | M4 | [Built-in structures](https://docs.slint.dev/latest/docs/slint/reference/property-types/builtin-structs/) | Expose only fields with verified native types and ownership.  |
| S035 | M1 | [Built-in enumerations](https://docs.slint.dev/latest/docs/slint/reference/property-types/builtin-enums/) | Validate spelling and allowed choices from the target property.  |
| S036 | M4 | [Arrays and models](https://docs.slint.dev/latest/docs/slint/reference/property-types/arrays-and-models/) | Distinguish row mutation from whole-model replacement. Test insertion, sorting and empty data.  |
| S037 | Native | [Special types](https://docs.slint.dev/latest/docs/slint/reference/property-types/other-types/) | Keep easing, key values and specialized types on their native paths.  |
| S038 | M2 | [Type conversions](https://docs.slint.dev/latest/docs/slint/reference/language/type-conversions/) | Reject silent narrowing and incompatible units. Document explicit conversions.  |

## 4. Expressions, functions and events

| ID | Stage | Slint reference | Ruvue mapping and acceptance criteria |
| --- | --- | --- | --- |
| S039 | M2 | [Fields, indices and conditions](https://docs.slint.dev/latest/docs/slint/reference/language/expressions/) | Check field ownership, bounds and both branch types.  |
| S040 | M2 | [Operators](https://docs.slint.dev/latest/docs/slint/reference/language/operators/) | Check precedence, string addition, equality and boolean short-circuit behavior.  |
| S041 | M2 | [Statements](https://docs.slint.dev/latest/docs/slint/reference/language/statements/) | Support typed assignments and standalone increments. Preserve value semantics when a result is consumed. [A29](slint-probes.md#a29) |
| S042 | M2 | [Functions](https://docs.slint.dev/latest/docs/slint/reference/language/functions/) | Validate argument count, result type, visibility and call site.  |
| S043 | M2 | [Purity](https://docs.slint.dev/latest/docs/slint/reference/language/evaluation-and-purity/) | Only pure dependencies belong in lazy computed bindings. [A07](slint-probes.md#a07) [A08](slint-probes.md#a08) |
| S044 | M2 | [Callbacks](https://docs.slint.dev/latest/docs/slint/reference/language/callbacks/) | Check the public callback signature and parameter order when connecting handlers. [A27](slint-probes.md#a27) |
| S045 | M4 | [Returning callbacks](https://docs.slint.dev/latest/docs/slint/reference/language/callbacks/) | Require an immediate result wherever Slint expects one.  |
| S046 | M4 | [Callback aliases](https://docs.slint.dev/latest/docs/slint/reference/language/two-way-bindings/) | Verify the entire signature on forwarding. Keep callback routing separate from property links.  |
| S047 | M2 | [Math](https://docs.slint.dev/latest/docs/slint/reference/global-functions/math/) | Check rounding, precision and exceptional arguments per function. [A30](slint-probes.md#a30) |
| S048 | Native | [Platform](https://docs.slint.dev/latest/docs/slint/reference/platform/) | Access platform services through a native interface with explicit platform coverage.  |
| S049 | M1 | [Font weight](https://docs.slint.dev/latest/docs/slint/reference/global-namespaces/font-weight/) | Check native integer weight or component enum, including fallback behavior.  |
| S050 | M4 | [Translation and resources](https://docs.slint.dev/latest/docs/slint/reference/global-functions/builtinfunctions/) | Check translations, resource resolution and global helpers independently. [A26](slint-probes.md#a26) |
| S051 | M3 | [External logic](https://docs.slint.dev/latest/docs/slint/reference/language/evaluation-and-purity/) | Route unsupported business logic through a selected engine when available. Diagnose it in native mode.  |

## 5. Conditions, models, states and animation

| ID | Stage | Slint reference | Ruvue mapping and acceptance criteria |
| --- | --- | --- | --- |
| S052 | M4 | [Conditional instances](https://docs.slint.dev/latest/docs/slint/reference/language/repetition-and-conditional-elements/) | v-if creates and removes elements. Check lifetime, state and layout. [A10](slint-probes.md#a10) [A25](slint-probes.md#a25) |
| S053 | M4 | [Repeated instances](https://docs.slint.dev/latest/docs/slint/reference/language/repetition-and-conditional-elements/) | v-for binds rows and indices. Validate model notifications and scoping. [A10](slint-probes.md#a10) [A24](slint-probes.md#a24) |
| S054 | Experimental | [Match](https://docs.slint.dev/latest/docs/slint/reference/language/repetition-and-conditional-elements/) | Keep experimental syntax disabled.  |
| S055 | M4 | [States and conditions](https://docs.slint.dev/latest/docs/slint/reference/language/states-and-transitions/) | Validate active-state selection and default behavior. [A18](slint-probes.md#a18) |
| S056 | M4 | [State overrides](https://docs.slint.dev/latest/docs/slint/reference/language/states-and-transitions/) | Verify precedence, restoration and geometry when no condition matches.  |
| S057 | M4 | [Animation](https://docs.slint.dev/latest/docs/slint/reference/language/animations/) | Limit targets to supported properties and verify easing, duration and interruption. [A18](slint-probes.md#a18) |
| S058 | M4 | [Transitions](https://docs.slint.dev/latest/docs/slint/reference/language/states-and-transitions/) | Check entry and exit ordering and interrupted transitions.  |

## 6. Geometry and CSS Lite

| ID | Stage | Slint reference | Ruvue mapping and acceptance criteria |
| --- | --- | --- | --- |
| S059 | M1 | [Geometry](https://docs.slint.dev/latest/docs/slint/reference/language/geometry/) | Separate layout-controlled geometry from explicit coordinates and stacking.  |
| S060 | M1 | [Size constraints](https://docs.slint.dev/latest/docs/slint/reference/layouts/overview/) | Check min, max, preferred and fixed dimensions on both axes.  |
| S061 | M1 | [Horizontal layout](https://docs.slint.dev/latest/docs/slint/reference/layouts/horizontallayout/) | Default row flex uses one line. Verify alignment and stretch. [A14](slint-probes.md#a14) |
| S062 | M1 | [Vertical layout](https://docs.slint.dev/latest/docs/slint/reference/layouts/verticallayout/) | Column flex uses a vertical box. Test conditional and repeated children. [A24](slint-probes.md#a24) |
| S063 | M1 | [Spacing and padding](https://docs.slint.dev/latest/docs/slint/reference/layouts/overview/) | Apply gaps and padding through a real layout. Check side-specific overrides. [A28](slint-probes.md#a28) |
| S064 | M1 | [Stretch factors](https://docs.slint.dev/latest/docs/slint/reference/layouts/overview/) | Distribute space by axis while respecting minimum and maximum constraints.  |
| S065 | M1 | [Flexbox layout](https://docs.slint.dev/latest/docs/slint/reference/layouts/flexboxlayout/) | CSS defaults to no wrapping. Check explicit wrap, reverse directions and narrow windows. [A13](slint-probes.md#a13) |
| S066 | M1 | [Axis alignment](https://docs.slint.dev/latest/docs/slint/reference/layouts/flexboxlayout/) | Check justify-content and align-items against native enum choices.  |
| S067 | M1 | [Line alignment and gaps](https://docs.slint.dev/latest/docs/slint/reference/layouts/flexboxlayout/) | Map align-content and per-axis gaps only on supported layouts.  |
| S068 | M1 | [Item order and alignment](https://docs.slint.dev/latest/docs/slint/reference/layouts/flexboxlayout/) | Check order and align-self against visual, keyboard and accessibility order. [A13](slint-probes.md#a13) |
| S069 | M1 | [Grid and Row](https://docs.slint.dev/latest/docs/slint/reference/layouts/gridlayout/) | Convert one-based CSS positions to zero-based native cells. Check spans separately. [A15](slint-probes.md#a15) |
| S070 | M1 | [Default geometry](https://docs.slint.dev/latest/docs/slint/reference/language/geometry/) | Preserve implicit dimensions. Guard against parent and child binding cycles.  |

## 7. Drawing, text and resources

| ID | Stage | Slint reference | Ruvue mapping and acceptance criteria |
| --- | --- | --- | --- |
| S071 | M1 | [Visibility and clipping](https://docs.slint.dev/latest/docs/slint/reference/common/) | Check opacity, layout participation, clipping and hit testing independently. [A25](slint-probes.md#a25) |
| S072 | M4 | [Transforms](https://docs.slint.dev/latest/docs/slint/reference/common/) | Test transform origin and conversion between local and window coordinates.  |
| S073 | M1 | [Rectangle](https://docs.slint.dev/latest/docs/slint/reference/elements/rectangle/) | Validate border width, color, background, radius and decorated layout bounds.  |
| S074 | M4 | [Shadows](https://docs.slint.dev/latest/docs/slint/reference/elements/rectangle/) | Check extents, clipping and backend support. [A19](slint-probes.md#a19) |
| S075 | M1 | [Text](https://docs.slint.dev/latest/docs/slint/reference/elements/text/) | Verify font selection, alignment, wrapping, elision and scaling.  |
| S076 | Native | [Styled text](https://docs.slint.dev/latest/docs/slint/reference/elements/styledtext/) | Retain native rich text behavior and resource handling.  |
| S077 | M1 | [Image rendering](https://docs.slint.dev/latest/docs/slint/reference/elements/image/) | Validate fit, aspect ratio, clipping and high-DPI assets.  |
| S078 | Native | [Paths](https://docs.slint.dev/latest/docs/slint/reference/elements/path/) | Preserve native path commands and fill behavior.  |
| S079 | M1 | [Accessibility](https://docs.slint.dev/latest/docs/slint/reference/common/) | Expose meaningful roles, labels, values and actions. Verify assistive navigation. [A26](slint-probes.md#a26) |

## 8. Input and gestures

| ID | Stage | Slint reference | Ruvue mapping and acceptance criteria |
| --- | --- | --- | --- |
| S080 | M2 | [TouchArea](https://docs.slint.dev/latest/docs/slint/reference/gestures/toucharea/) | Verify click, drag-out and cancellation. Preserve keyboard activation on standard controls.  |
| S081 | M4 | [Flickable](https://docs.slint.dev/latest/docs/slint/reference/gestures/flickable/) | Validate viewport bounds, scrolling, clipping and input routing.  |
| S082 | Native | [Swipe gestures](https://docs.slint.dev/latest/docs/slint/reference/gestures/swipegesturehandler/) | Check direction, cancellation and interaction with scrolling.  |
| S083 | Native | [Scale and rotation gestures](https://docs.slint.dev/latest/docs/slint/reference/gestures/scalerotategesturehandler/) | Verify multiple pointers, centers and cancellation on supported platforms.  |
| S084 | Native | [Drag source](https://docs.slint.dev/latest/docs/slint/reference/drag-and-drop/dragarea/) | Keep native data and lifetime rules for drag sessions.  |
| S085 | Native | [Drop target](https://docs.slint.dev/latest/docs/slint/reference/drag-and-drop/droparea/) | Check accepted formats, feedback and completion.  |
| S086 | M4 | [Keyboard navigation](https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/overview/) | Test Tab order, modifiers, shortcuts and IME composition.  |
| S087 | M4 | [Focus scope](https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/focusscope/) | Test forwarding, restoration and changes when elements disappear.  |
| S088 | M2 | [Text input](https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/textinput/) | Separate editing, acceptance and programmatic writes. Guard against feedback. [A21](slint-probes.md#a21) [A22](slint-probes.md#a22) |
| S089 | Native | [Text input interface](https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/textinputinterface/) | Keep backend editing and composition semantics.  |

## 9. Windows, hosts and libraries

| ID | Stage | Slint reference | Ruvue mapping and acceptance criteria |
| --- | --- | --- | --- |
| S090 | M1 | [Window](https://docs.slint.dev/latest/docs/slint/reference/window/window/) | Check root properties, title, sizing, scaling and host ownership.  |
| S091 | M4 | [Dialog](https://docs.slint.dev/latest/docs/slint/reference/window/dialog/) | Validate button roles, acceptance, cancellation and platform ordering.  |
| S092 | M4 | [Popup window](https://docs.slint.dev/latest/docs/slint/reference/window/popupwindow/) | Check anchor coordinates, open and close behavior and focus restoration.  |
| S093 | M4 | [Context menus](https://docs.slint.dev/latest/docs/slint/reference/window/contextmenuarea/) | Preserve keyboard access, disabled items and submenu handling.  |
| S094 | Native | [Tooltip](https://docs.slint.dev/latest/docs/slint/reference/window/tooltip/) | Check triggering, delay and accessible descriptions.  |
| S095 | Native | [Window move area](https://docs.slint.dev/latest/docs/slint/reference/window/windowmovearea/) | Exclude interactive controls and test platform-specific behavior.  |
| S096 | Native | [System tray](https://docs.slint.dev/latest/docs/slint/reference/window/systemtrayicon/) | Use a top-level native host path. Verify availability, lifetime and exit conditions.  |
| S097 | M3 | [Timer](https://docs.slint.dev/latest/docs/slint/reference/timer/) | Confirm start, stop, repetition and teardown on the native event loop.  |
| S098 | M1 | [Standard widgets](https://docs.slint.dev/latest/docs/slint/reference/std-widgets/overview/) | Import only used exports.  |
| S099 | M3 | [Host callbacks and views](https://docs.slint.dev/latest/docs/slint/reference/common/) | Schedule UI work on the UI thread. Separate native view lifetime from the engine adapter.  |

## Upgrade checks

1. Compile the example and compare imports, spacing, labels and direction. Check conflicts, invalid properties, missing assets and invalid units.
2. Test the counter's input permissions, pure computation, two-way links and callback counts. Separate successful compilation from behavioral equivalence.
3. Compare Recorder against handwritten Slint using the same script. Check initial state, duration, name edits, theme and reset. Preserve trimming and numeric formatting semantics.
4. Verify fonts, scaling, focus, IME, accessibility, gestures, tray and GPU composition per platform. Mark untested platforms explicitly.
5. Record versions and edition. Rerun A01–A30 and inspect warnings, expected failures and experimental switches. Append new identifiers without renumbering existing entries.

## Reference baseline

Reference links track the latest documentation. Use the [pinned compiler snapshot](https://github.com/slint-ui/slint/tree/5d235f5fbf237c74d18c1c6af4dd1821fe46acd0/internal/compiler), [build crate](https://docs.rs/slint-build/1.19.1/slint_build/) and [edition guide](https://docs.slint.dev/latest/docs/slint/guide/language/concepts/editions/) to reproduce the baseline. Check the installed Cargo package's .cargo_vcs_info.json. Verify built-in elements, type registration and experimental flags before exposing grammar that merely parses.
