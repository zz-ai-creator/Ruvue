# Static contract 1.0

> This milestone describes an earlier release. See [M7](m7.md) for current script execution, callbacks and engine selection.

English · [简体中文](static-v1.zh-CN.md)

Frozen on 2026-12-17 for the workspace compiler with Slint 1.19.1, edition 1.19. The [matrix](specification/slint-capabilities.md) describes candidates. Only the specific mappings below enter the contract.

## F1 · Scope and evidence

80 verified mappings, 5 deferred, 12 native-only and 2 host responsibilities. Numbers refer to the 53 [cases](../crates/ruvue-backend-slint/tests/static-v1.json) in file order. Some cases exercise several mappings together. The [test](../crates/ruvue-backend-slint/tests/freeze.rs) checks the emitted fragment, Slint validation, and the diagnostic and source location after a single replacement. A shared negative case tests the combined example. S010 also checks a deprecation warning.

| ID | Area | Case and expected fragment or decision |
|---|---|---|
| S001 | UTF-8 files | 1 · `東京` |
| S002 | Identifiers | 2 · `root.rv-alpha` |
| S003 | Component inheritance | 3 · `@children` |
| S004 | Element IDs | 4 · `rv-child-snapshot.rv-result` |
| S005 | Imports and aliases | 3 · `@children` |
| S006 | Exports and re-exports | 5 · `Panel as RuvueLib` |
| S007 | Default children | 3 · `@children` |
| S008 | Named slots | Deferred pending stable Slint syntax |
| S009 | Interfaces | Deferred pending stable Slint syntax |
| S010 | Deprecation | 6 · `parent.width` |
| S011 | Native entry points | 5 · `Panel as RuvueLib` |
| S012 | Input property | 7 · `rv-heading: "Profile"` |
| S013 | Output property | 4 · `rv-child-snapshot.rv-result` |
| S014 | In-out property | 8 · `rv-enabled <=> root.rv-autosave` |
| S015 | Private property | 9 · `root.rv-username =` |
| S016 | One-way binding | 10 · `root.rv-active ?` |
| S017 | Assignment | 9 · `root.rv-username =` |
| S018 | Two-way links | 8 · `rv-enabled <=> root.rv-autosave` |
| S019 | Field links | Deferred until row identity and write permissions are defined |
| S020 | Change notification | 11 · `changed rv-running` |
| S021 | Initialization | 12 · `init =>` |
| S022 | Globals | 13 · `Palette.background` |
| S023 | Static types | 10 · `root.rv-active ?` |
| S024 | Integer and float | 14 · `<int> rv-n: 16777217` |
| S025 | Boolean | 10 · `root.rv-active ?` |
| S026 | Lengths | 15 · `root.rv-size * 1px` |
| S027 | Percentages | 16 · `parent.width` |
| S028 | Duration and angle | 17 · `interval: 1s` |
| S029 | String interpolation | 18 · `"" + root.rv-n` |
| S030 | Color and brush | 19 · `@linear-gradient` |
| S031 | Gradients and color functions | 19 · `@linear-gradient` |
| S032 | Images | 20 · `@image-url` |
| S033 | Structs and enums | 21 · `density: compact` |
| S034 | Built-in structures | Deferred until ownership and field types have stable mappings |
| S035 | Built-in enumerations | 21 · `density: compact` |
| S036 | Arrays and models | 22 · `rv-loop-user.name` |
| S037 | Special types | Native Slint representation retained to preserve type semantics |
| S038 | Type conversions | 14 · `<int> rv-n: 16777217` |
| S039 | Fields, indices and conditions | 22 · `rv-loop-user.name` |
| S040 | Operators | 23 · `root.rv-username !=` |
| S041 | Statements | 24 · `let rv-local-value` |
| S042 | Functions | 25 · `Math.max` |
| S043 | Purity | 23 · `root.rv-username !=` |
| S044 | Callbacks | 26 · `rv-event-submitted` |
| S045 | Returning callbacks | 27 · `validate(rv-arg)` |
| S046 | Callback aliases | 26 · `rv-event-submitted` |
| S047 | Math | 25 · `Math.max` |
| S048 | Platform | Native platform or window service depends on backend |
| S049 | Font weight | 28 · `font-weight: 700` |
| S050 | Translation and resources | 29 · `@tr(` |
| S051 | External logic | Host selects an optional script engine |
| S052 | Conditional instances | 30 · `if root.rv-active` |
| S053 | Repeated instances | 22 · `rv-loop-user.name` |
| S054 | Match | Deferred pending stable Slint syntax |
| S055 | States and conditions | 31 · `Palette.foreground` |
| S056 | State overrides | 31 · `Palette.foreground` |
| S057 | Animation | 32 · `animate opacity` |
| S058 | Transitions | 32 · `animate opacity` |
| S059 | Geometry | 33 · `min-width: 448px` |
| S060 | Size constraints | 33 · `min-width: 448px` |
| S061 | Horizontal layout | 34 · `padding-left: 32px` |
| S062 | Vertical layout | 34 · `padding-left: 32px` |
| S063 | Spacing and padding | 34 · `padding-left: 32px` |
| S064 | Stretch factors | 35 · `horizontal-stretch: 2` |
| S065 | Flexbox layout | 36 · `FlexboxLayout` |
| S066 | Axis alignment | 36 · `FlexboxLayout` |
| S067 | Line alignment and gaps | 36 · `FlexboxLayout` |
| S068 | Item order and alignment | 37 · `layout-order: 2` |
| S069 | Grid and Row | 38 · `rowspan: 2` |
| S070 | Default geometry | 39 · `width: parent.width` |
| S071 | Visibility and clipping | 40 · `visible: root.rv-shown` |
| S072 | Transforms | 41 · `transform-rotation` |
| S073 | Rectangle | 39 · `width: parent.width` |
| S074 | Shadows | 42 · `drop-shadow-blur` |
| S075 | Text | 43 · `wrap: char-wrap` |
| S076 | Styled text | Native Slint representation retained to preserve type semantics |
| S077 | Image rendering | 20 · `@image-url` |
| S078 | Paths | Native Slint representation retained to preserve type semantics |
| S079 | Accessibility | 44 · `accessible-label: "Search"` |
| S080 | TouchArea | 45 · `clicked =>` |
| S081 | Flickable | 46 · `content-height: 120px` |
| S082 | Swipe gestures | Native input and gesture arbitration depends on backend |
| S083 | Scale and rotation gestures | Native input and gesture arbitration depends on backend |
| S084 | Drag source | Native input and gesture arbitration depends on backend |
| S085 | Drop target | Native input and gesture arbitration depends on backend |
| S086 | Keyboard navigation | 47 · `rv-child-editor.focus()` |
| S087 | Focus scope | 47 · `rv-child-editor.focus()` |
| S088 | Text input | 48 · `text <=> root.rv-title` |
| S089 | Text input interface | Native input and gesture arbitration depends on backend |
| S090 | Window | 49 · `export component App inherits Window` |
| S091 | Dialog | 50 · `kind: cancel` |
| S092 | Popup window | 51 · `rv-child-info.show()` |
| S093 | Context menus | 52 · `activated =>` |
| S094 | Tooltip | Native platform or window service depends on backend |
| S095 | Window move area | Native platform or window service depends on backend |
| S096 | System tray | Native platform or window service depends on backend |
| S097 | Timer | 17 · `interval: 1s` |
| S098 | Standard widgets | 53 · `value <=> root.rv-level` |
| S099 | Host callbacks and views | Host owns native view and callback lifetimes |

## F2 · Compiler rules

Scripts use `.value`, templates unwrap bindings and `ref(0)` infers an integer. Rows are read-only. Gradients, event forwarding, symmetric transitions and focus actions cover the tested forms only. Scheduling uses Slint Timer. Arbitrary JS and implicit lifecycle or timer helpers are excluded.

Use `Window` for application windows. `div` maps to native layout. Button and touch clicks map to `clicked`. Text owns its height. Default models use text for TextInput and LineEdit, value for Slider and SpinBox, checked for Switch and CheckBox, and modelValue for local components.

## F5 · Interaction and platform limits

The [native suite](workspace.md) exercises [Settings, Bindings and Events](../crates/ruvue-backend-slint/tests/native-p1/acceptance.rs) through a testing backend, including reset, text, visibility, two-way updates and keyboard submission counts. [Model comparisons](../crates/ruvue-backend-slint/tests/native-p1/probe.rs) cover insert, replace, reorder, remove and row updates. Native examples do not require a JS engine.

Manual OS checks remain deferred. The simulated backend cannot establish real IME candidate behavior, screen reader output, system modality, native catalog switching, GPU behavior, microphone capture or portability to other systems.

## F6 · Compatibility

`ruvue capabilities --json` exposes `staticContract`, `frozen` and coverage. Fixes, diagnostics, tooling and optimizations continue. New semantics require a version review and compatibility tests.
