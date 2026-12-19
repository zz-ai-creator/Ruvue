# Rust-first Ruvue architecture and milestones

English · [简体中文](rust-first.zh-CN.md) · [Current design](design.md) · [Current language](language.md)

**First priority is Rust by default with optional TS/JS.** Start M23.0 next, followed by M23.1–23.3, M24, M25 and M26. Pause ongoing M22.13–14 tests and preserve the focus discrepancy and fixtures. Defer M22.15–18. Windowing, GPU tuning and Rufluent integration do not block this work.

### M23.0 acceptance

Freeze existing script and scriptless behavior. Plan for `ruvue new DIR` to create an explicit Rust script in an `.rv` file and use the existing prepared host without default script dependencies. Propose `--lang rust|ts|js` for new projects. Validate engine compatibility without silently loading a VM. Preserve existing manifests and setup syntax. Review changes to crate feature defaults separately.

Verify a clean scaffold, CLI checks, interaction, desktop startup, release dependency tree, native behavior and no VM. Check zero warm compilation and linking on template or CSS edits and a local rebuild on a Rust body edit. Test TS and JS on both engines and verify rollback before pausing. M23 completes component composition. M24 verifies the shared Rust contract, scheduling and lifecycle across languages.

M20 and M21 are implemented. For forms, lists, sibling components and live updates delivered after review, see [Native Rust views, components and live updates](native-views.md). The remaining milestones describe planned work. Engine defaults are unchanged.

[M22](m22-plan.md) is paused after stage 22.12 of the [list scaling plan](m22-scaling.md). The [final list review](m22-scaling-review.zh-CN.md) keeps fixed-height windowing in an isolated Rust test host. The [viewport review](m22-viewport-review.zh-CN.md) covers paint invalidation, clipped subtrees and the cost of retaining 10,000 rows. The [reorder review](m22-reorder-review.zh-CN.md) covers native identity and measurement. See the [incremental update review](m22-incremental-review.zh-CN.md), [final architecture and performance review](m22-final-review.zh-CN.md) and the separate [optional internationalization proposal](i18n-plan.zh-CN.md) in Chinese.

## 1. Decision and scope

A component consists of **a template, styles and an optional standard Rust module**. The template describes structure and bindings. CSS Lite describes appearance. Rust supplies data and behavior. An author may choose TS/JS for the behavior of an individual component. Both paths share one component contract, instance tree, update scheduler and Ruvis backend.

Three goals need independent evidence.

1. **Native operation.** Applications composed of Rust and static components support editing, lists, asynchronous work and components from other packages. Building and running them requires no JS engine, Node, script bootstrap or dummy interpreter.
2. **One set of semantics.** Rust, TS and JS parents can use the same Rust control. Tests cover model rejection, slot scope, focus, unmount and failures across languages.
3. **Incremental migration.** Keep the meaning of existing `<script setup>`, `lang="ts"`, `lang="js"` and scriptless files. Validate native capability, migration and scaffolding defaults separately. Move the new-project default to M23.0. Existing applications keep their configuration.

The first version excludes general TS to Rust conversion, two scripts in one component, a full browser or Vue runtime, live replacement of Rust dynamic libraries and untrusted native plugins. Ruvis owns native input, layout, drawing and accessibility. Application libraries own media, scenes and edit history. Component library migration is a separate decision. The proposal requires no changes in other repositories.

### Starting points

| Current implementation | Keep | Separate |
| --- | --- | --- |
| The [compiler](../crates/ruvue-compiler/src/lib.rs) calls `Setup::parse` and derives `Component::public_api` from setup | SFC, template tree, styles, spans and public queries | Produce a language-independent contract before selecting behavior |
| The [component emitter](../crates/ruvue-backend-ruvis/src/emit/components.rs) generates JS sites and factories. [components.js](../crates/ruvue-backend-ruvis/src/emit/components.js) manages instances | Slot projection, scoped styles, row keys and generations | Move instance ownership, models, context lookup and teardown order into Rust |
| [setup.js](../crates/ruvue-compiler/src/setup.js) and [reactive.js](../crates/ruvue-runtime/src/reactive.js) track dependencies, cache and batch writes | Dynamic read tracking, local caching, sparse and dense transport | Rust manages validity and publication of shared bindings. VM objects stay local |
| [Session](../crates/ruvue-runtime/src/session.rs) evaluates JS at mount. [Worker](../crates/ruvue-runtime/src/worker.rs) drives Session | Thread isolation, event policies, revisions, limits and statistics | Worker drives the component runtime and creates a script session on demand |
| The [build library](../crates/ruvue-build/src/lib.rs) selects a host with `script.is_some()`. The [native path](../crates/ruvue-backend-ruvis/src/emit/native.inc) already creates windows | Cargo builds, Ruvis synchronization and the static path | Determine behavior, VM requirements and specialized builds independently |

Disabling default features on `ruvue` can remove QuickJS and V8 from that package's normal dependencies. A complete application also needs checks of transitive and build dependencies, linking and execution. Today `engine = "native"` rejects applications with scripts.

## 2. Minimal conventions for standard Rust

**The Rust script has one syntax, a regular Rust module.** The author can extract its body into a module of the owning crate for Rust 2024 tools. Generated glue goes into a private child module with normal Rust visibility. Variables, types, borrows, macros and control flow retain Rust semantics. There are no implicit imports, hidden `impl` blocks, injected derives or assignment rewrites.

### 2.1 A type alias for a single value

```vue
<template>
    <window title="Counter" width="320px" height="180px">
        <div class="stack">
            <text>Count {{ state }}</text>
            <text>Double {{ doubled }}</text>
            <button @click="increment">Increment</button>
        </div>
    </window>
</template>

<script lang="rust">
type State = i32;

fn increment(n: &mut State) {
    *n = n.saturating_add(1);
}

fn doubled(n: &State) -> i32 {
    n.saturating_mul(2)
}
</script>

<style scoped>
.stack { display: flex; flex-direction: column; gap: 8px; padding: 16px; }
</style>
```

`State` names the private state type. The template name `state` denotes the whole value. An alias may also name an existing editor object. `Default::default()` supplies the initial value. The template's reference to `doubled` makes it a derived binding. The parameter name in `increment` is arbitrary.

### 2.2 A struct for named fields and methods

```vue
<template>
    <div class="row">
        <input v-model="name" :aria-label="label" />
        <text>{{ greeting }}</text>
        <button @click="clear">Clear</button>
    </div>
</template>

<script lang="rust">
struct Props {
    label: String,
}

#[derive(Default)]
struct State {
    name: String,
}

enum Emit {
    Cleared(String),
}

impl State {
    fn greeting(&self) -> String {
        format!("Hello, {}", self.name)
    }

    fn clear(&mut self) -> Emit {
        Emit::Cleared(std::mem::take(&mut self.name))
    }
}
</script>

<style scoped>
.row { display: flex; gap: 8px; }
</style>
```

The parent supplies `label` and receives the previous value via `@cleared`. Without the derived value and button the entire `impl State` can disappear. An input-only component can declare just `Props`. A fixed layout can omit the script.

### 2.3 Existing Rust projects

```vue
<script lang="rust" src="./timeline.rs"></script>
```

External files follow the same rules. A nonempty body conflicts with `src`. Resolve the file relative to the SFC, build it in the declaring Cargo package and track it as a build input. Each SFC creates a module. Share business types through ordinary imports such as `use crate::editor::Editor;`. Avoid compiling the script twice through a separate handwritten `mod`. Put shared logic in ordinary Rust modules. Free functions can call public methods of an existing `State` type from another crate without an inherent implementation.

### 2.4 Recognize declarations only for specific purposes

| Need | Convention | Limits and diagnostics |
| --- | --- | --- |
| Initialization | With state, use a single `fn init() -> State` or `fn init(props: &Props) -> State` when supplied, otherwise require `State: Default` | Run once at creation. Prop changes, reordering and `v-show` preserve edits |
| Reading | `state.name`, `props.label` or unambiguous `name` and `label` | Direct field shorthand requires a local named struct. Use qualified paths or getters for aliases, external types and private business data. Qualify collisions |
| Derived values | Template-referenced `fn greeting(&self) -> String` or `fn doubled(n: &State) -> i32` | May take additional `&Props` and `&Models`. Side effects are prohibited. Shared borrows cannot prove purity. Reuse only within a stable evaluation by default |
| Events | `@click="clear"` or `@input="rename"` with a method or free function | Optional receiver or state reference, read-only inputs, then event arguments. Register eligible declarations and connect only active bindings. Reject ambiguity between a method and a free function |
| Output | `enum Emit` and returns of `()`, `Emit`, `Option<Emit>` or `Vec<Emit>` | Unit or tuple variants. Preserve argument order, returned order and repeated requests |
| Lifecycle | Optional `mounted`, `props_changed` and `unmounted` | Reserve defined hook signatures only. Specify mount, input batch and logical teardown separately. `Drop` manages Rust resources |
| Helpers | Ordinary imports, structs, enums, generics, traits, macros and tests | Discover boundaries statically. Initially require explicit wrappers for macro-generated or conditional boundaries. Leave internal implementation to rustc |

Omitting state, using an alias, declaring fields alone and adding methods when needed cover four levels of complexity. Defer `<state>`, `<props>`, a `component!` DSL and `<script setup lang="rust">`. Combining loose fields with free functions taking `self` would require reconstructing Rust syntax contexts. Revisit shorthand only if it measurably cuts authoring and repair work while preserving tooling.

## 3. Component contracts and templates

### 3.1 Public interface

Generate the same `ComponentApi` from `Props`, `Models`, `Emit`, slot outlets and explicitly exposed values. Rust `pub` keeps its module meaning. A field readable by a template stays private to the component unless exposed. Parent references read only exposed values. The initial proposal uses optional `struct Exposed` and `fn expose(&self) -> Exposed`. Private state requires no `Clone`, `Serialize` or thread transfer.

- Map `file_name` to `fileName` and `FileOpened` to `fileOpened`. Record both spellings. Specify abbreviation, alias and existing TS case rules. Initially support ASCII words with tested round trips and reject collisions at build time.
- Report missing required fields at the call site. `Option<T>` allows absence. Explicit `false`, zero and empty strings remain values. Use Rust methods such as `unwrap_or` for defaults. Track absence, explicit JS `undefined` and `null` according to the contract. Convert only where allowed. Use presence bits at new boundaries. Preserve existing optional Boolean and explicit `undefined` defaults in the compatibility frontend.
- Start with `bool`, `String`, exact `i32` and finite floats. Record float widths and verify current `number/int/float` ranges. Add optional values, homogeneous arrays, flat records and typed handles. Integers beyond JS precision need explicit conversion. Private Rust types are unrestricted.
- Prefer direct type-checked calls between native components. Use versioned descriptors and codecs across languages. Initially limit public cross-package contracts to shared types. Rust borrows, closures and domain objects cannot implicitly become JS objects.

### 3.2 Ownership of writes

`<input v-model="name"/>` writes a local mutable field. Declare ports for parent bindings in `Models`.

```rust
struct Models {
    model_value: bool,
}

enum Emit {
    UpdateModelValue(bool),
    Change(bool),
}

fn toggle(m: &Models) -> Vec<Emit> {
    let next = !m.model_value;
    vec![Emit::UpdateModelValue(next), Emit::Change(next)]
}
```

`model_value` maps to default `v-model` and `checked` to `v-model:checked`. Each model declares its update signature. Templates can forward `v-model="model_value"` directly. Only a script issuing requests needs the corresponding variant. `UpdateModelValue` and `UpdateChecked` match `update:modelValue` and `update:checked` with identical types. An `Update…` variant without a matching model follows ordinary event rules. Reject duplicate public names.

| Parent input | Authority | After a child request |
| --- | --- | --- |
| Optional model absent | Child local value | Update locally, notify according to the contract and retain presence information |
| Initial value alone | Local copy following actual upstream changes | Unrelated parent refreshes preserve local edits |
| `v-model` or a value and update listener | Parent | A direct binding updates the shared value before notification. With an explicit listener the parent may accept, transform or reject. Commit the parent's value |

Let the parent keep `false` and reject every update. Each of two activations must produce `update:modelValue(true)` followed by `change(true)`. Both leave the control false. Correct speculative UI edits even when the authoritative value stayed unchanged. Check text, selection policy, accessible value and events. TS `defineModel().isBound` records upstream presence separately from controlled behavior.

Use `T` for a required `Models` field and `Option<T>` for an optional one whose current value can be absent. Requests carry `T`. Record upstream presence separately. Use read-only getters for defaults. A parent assignment refreshes the child without emitting another request. Distinguish missing upstream input, local ownership and a rejected update.

### 3.3 Template expressions and projection

| Construct | Rust component | Existing TS/JS component |
| --- | --- | --- |
| Interpolation, dynamic properties, classes and styles | Fields, row fields, named derived values, Boolean negation, same-type comparisons and short-circuit logic | Use shared bindings where equivalence is proven. Delegate other expressions to the VM |
| Arithmetic, formatting and defaults | Start with ordinary Rust getters | Preserve JS operators, optional chaining, nullish coalescing, identity and evaluation order |
| Events | Start with handler names and explicit row key arguments checked by rustc | Preserve supported calls, assignments, `$event` and modifiers |
| `v-if`, `v-show` and `v-for` | Shared instance management and view instructions with stable keys | Preserve observable behavior including the current single-level list scope |

Report unsupported Rust expressions at the source and suggest a helper. Never start JS implicitly. Forbid writes in read bindings. Conditions require Boolean values. Rust `Display` can format text. Agree on shared formats explicitly.

Slot expressions, event capture and scoped selectors belong to the declaring component. Resolve context along rendered ancestors including the slot host. CSS variables, fonts, direction and structural selectors follow the projected tree. `v-if` destroys instances. `v-show` keeps state and timers. Reordering preserves keyed instances. Removing and recreating a key allocates a fresh generation. Reject duplicates before updating the view.

## 4. Compiler and runtime architecture

```text
.rv / .vue
    ├─ template + CSS Lite ────────────┐
    ├─ Rust module → typed bindings ───┤
    └─ JS / erasable TS → VM actions ──┘
                       ↓
      Component contract + binding plan + source map
                       ↓
        Rust component runtime (one owner per root)
           ├─ typed Rust state and functions
           └─ optional script adapter → QuickJS / V8
                       ↓
       versioned UI changes ↔ input and observations
                       ↓
              Ruvis scene on the UI thread
```

### 4.1 Compilation artifacts

Separate responsibilities inside existing crates first. Consider splitting packages once dependency tests establish the boundaries. Names below describe proposed interfaces.

| Location | Responsibilities |
| --- | --- |
| `ruvue-parser` | Extract blocks, `lang`, `src` and byte ranges. Reject duplicate scripts. Cover raw strings, comments, generics and closing tag boundaries |
| `ruvue-compiler` | Frontends emit `ComponentDef` with contracts, origins, imports, behavior kind and required capabilities. Parse Rust declarations and generate type checks. Continue processing setup and erasable TS |
| `ruvue-compiler` | `BindingPlan` records source fields, target properties, direction, event signature, row key, scope, dependencies, evaluation mode and source spans. One app may contain static bindings, Rust functions and VM callbacks |
| `ruvue-build` | Resolve packages, generate modules and register factories for Cargo and rustc. Compilation never runs component logic. Build scripts never launch nested Cargo builds |
| `ruvue-runtime` | Manage instances, inputs, models, invalidation, timers, tasks, queues, publication and diagnostics. Test core behavior with an in-memory host independent of Ruvis and script engines |
| Optional script adapter | Load scripts, retain VM values, invoke user functions, convert boundary types and handle exceptions and microtasks. Keep `ScriptEngine` on this side |
| `ruvue-backend-ruvis` | Generate view descriptors and apply changes to handles, accessibility, focus, overlays, native input and presentation. Remove JS code generation that determines component ownership |
| `apps/cli` | Share resolution across `check`, `context`, `inspect`, `exports`, `tree`, `test`, `render`, `run` and `build`. Report actual execution mode and diagnostics |

Generate typed entry points from script declarations. Bind templates against the resulting contract. The Ruvue compiler checks names, contracts, writability and syntax. Rustc checks actual types, traits, visibility, ownership and lifetimes. The IR describes callable entries and observable relationships without interpreting Rust bodies. Keep `State` in its original layout. The existing Ruvis `Model` may temporarily consume formatted projections.

### 4.2 Instances, threads and lifecycle

- One worker per root serializes behavior. It constructs and destroys Rust state locally, avoiding a general `Send + Sync` bound. In mixed applications the VM runs on that worker. The UI thread owns native input, immediate editor feedback, focus, animation and drawing. Components cannot borrow `Scene` directly.
- Share static definitions and declaration sites. Instance identity includes parent, site, stable row key and generation. Events, references, timers, completions and context commands carry the target identity. Discard results for destroyed instances even if another row reuses their key.
- Initialize parent inputs, state and context before children. After the first view commit and reference publication, run `mounted` from children to parents. Run `props_changed` at most once per effective input batch. Schedule mount writes for the next turn with cycle protection. Verify existing TS ordering in M20 and preserve any established exceptions.
- At unmount, seal entry points and invalidate pending results. From children to parents, unsubscribe, cancel tasks, run `unmounted`, clear references and release resources once. Test hiding, removal, window blur and overlay closure independently.
- Resolve the nearest context provider. Native Rust can use typed keys and read-only services. Cross languages through declared snapshots and command IDs. Adapters keep VM identity for Symbols, objects and functions. Rust manages their scope and lifetime. JS descendants in the same VM can recover the original value across a Rust intermediate component. Diagnose attempts by Rust to consume undeclared JS service shapes.

### 4.3 Update order

1. Record native input with its revision before queuing an event that observed it. Retain `Ordered`, `Latest`, `Accumulate` and queue limits. Order clicks, key edges, edits, model requests and emitted events. Only coalesce explicitly permitted inputs.
2. Check the target generation, apply relevant inputs and invoke the typed handler. Mutations are ordinary local writes. Release mutable component borrows before dispatching returned events in order, ahead of the next external input.
3. Resolve acceptance, transformation and rejection at the model owner. Update affected child inputs, context, lists, derivations and bindings to a stable result. Report cycles with component and dependency paths. Test iteration and resource limits.
4. Compare observable values. Send changed properties, structural operations and necessary input corrections. Several actions can publish a single view while preserving the full event trace. New native input, synchronous script observations and async suspension may require earlier checkpoints.
5. Filter stale generations and input revisions, validate a complete batch and commit on the UI side. Process layout, focus and pointer observations afterwards. Defer resulting callbacks to later turns to avoid recursively running user code with a borrowed scene.

**Invalidation.** Start by checking the component involved in an action and affected downstream bindings. Use dependency tables for known template writes. Fall back to component checks for arbitrary methods, external crates, macros and interior mutation. A shared borrow does not guarantee purity. Avoid automatic cross-turn caching of arbitrary getters. External changes enter through task results, messages or explicit versions. Establish keyed `Vec<T>` correctness before adding incremental collections or viewport subscriptions based on measurements.

**Failure boundaries.** Business rejection is normal. On script errors, timeouts, invalid batches, cycles or unrecoverable handler failure, stop publication, close the affected root session, clean up and keep the last valid view for diagnosis. Atomicity covers view publication only. General rollback of Rust assignments, file writes and external calls is impossible. Native code has host privileges. A VM interrupt cannot recover a stuck native loop or process termination.

### 4.4 Async work and resources

Handlers synchronously update values such as `loading` before returning a task or scheduling managed work. Background tasks own their arguments and send transferable results. Never hold `&mut State` across a long `await`. Route results by instance generation and request sequence to ordinary handlers. Distinguish ordered queues from latest-result policies. Cancellation is cooperative and stale results must still be discarded. Timers and scenarios share a deterministic virtual clock with `advanceMs`.

Preserve [M18](m18.md) ownership rules for windows, async work, events and native handles. Native code calls its package's libraries directly. Use managed messages across threads and typed handles with generations across VM boundaries. Keep timelines, undo histories, decoded frames and GPU objects out of per-frame script transfers. [M19](m19.md) receives completed presentation output.

## 5. TS/JS on the Rust core

### 5.1 One scheduler with language-specific storage

| Concern | Rust core | Script adapter |
| --- | --- | --- |
| Structure | Creation, identity, ancestry, keys, mount, teardown, slots and references | Retain lexical environments for scripted instances, create and release on request |
| Observable state | Sources, versions, dependencies and committed projections | JS objects, closures, local refs, turn caches and pending writes |
| Derived values | Shared dependencies, invalidation and downstream updates | Batch JS evaluation, track actual reads, preserve identity and `computed(previous)` history |
| Models and events | Authority, destination, timing, signature and generation | Map `.value` and `emit` onto the same contract |
| Resources and errors | Budgets, task ownership, termination policy and source locations | Engine interrupts, microtasks, Promises, exceptions and reference release |

Every writable value has one owner. Native components hold Rust data and the VM holds private JS objects. The core maintains committed versions of published values. The adapter may keep versioned caches. JS evaluates local expressions and records dynamic reads. The core is the sole owner of the application instance tree, lifecycle and update queue. Native builds never load `reactive.js`, `setup.js` or `components.js`.

**Adapter exchange.** Negotiate the contract version and capabilities for each scripted root. Send instance ID and generation, action ID, sequence, arguments, input revisions and necessary values. Return the sequence, public changes, dependencies and versions actually read, ordered events and cleanup requests. Synchronous observations can exchange the relevant subset early within the same action. Pass resources as handles. Keep the existing scalar paging initially. Verify ordering and errors before optimizing encoding.

**Proving single ownership.** Mount a keyed list, reorder it, remove a row, recreate its key and destroy the root. Record creation, projection, actions and destruction under Rust identities. Record only script environment allocation and release against those identities in the adapter. Match the traces entry by entry. Native children allocate no script environment. Reordering creates no instances. Recreating a row invalidates old callbacks. Closing the root leaves zero live instances and script environments. Run the legacy reference in a separate root and process.

### 5.2 Compilation decisions

| Source | Target |
| --- | --- |
| `defineProps`, `withDefaults`, `defineModel`, `defineEmits`, `defineExpose` | Shared contract. Run default factories once per relevant instance in the original language |
| `ref`, `computed` | Stable local IDs and observable outputs. Private values may stay in the VM. Keep complex calculations in JS |
| `provide/inject`, template refs, cleanup | Core resolves relationships and expiry. Adapter retains and invokes JS references |
| `{{ name }}`, `:disabled="locked"` | Native binding for published, typed values |
| `a + b`, `x?.label ?? fallback`, `items.map(...)` | Retain original evaluation until types, short-circuiting, overflow, negative zero and coercion are proven equivalent by differential tests |
| Imports, native functions and `async` | Preserve package boundaries and M18. Rust calls Rust directly |

### 5.3 A TS parent using a Rust child

Export the component from section 2.2 as `ClearField` in `kit`. The script parent retains familiar syntax.

```vue
<script setup lang="ts">
import { ClearField } from "kit"

const previous = ref("")
function remember(value: string) {
    previous.value = value
}
</script>

<template>
    <window title="Editor">
        <ClearField label="Name" @cleared="remember"/>
        <text>Previous {{ previous }}</text>
    </window>
</template>
```

After mounting, type `Ada`. The child updates its name and greeting locally. No script observes these fields, so the target is zero VM calls attributable to this input. On Clear, Rust takes the old name, clears the editor and delivers one `cleared("Ada")` to TS. The parent writes `previous` and the committed view shows `Previous Ada`. Repeat with plain JS and Rust parents while reusing exactly the same child. Compare event, text and focus traces.

### 5.4 One ordinary JS action

```ts
const count = ref(0)
const doubled = computed(() => count.value * 2)

function advance() {
    for (let i = 0; i < 10000; i++) count.value++
    if (doubled.value !== count.value * 2) throw Error("stale")
}
```

1. Send the handler ID, arguments and cache invalidations. Prefetch likely scalars based on previous reads. Load large strings and lists on demand. An observed read set is only a hint. Provide a fallback for unexpected reads.
2. Loop locally and read pending writes immediately. Evaluate derived values on demand against current writes. Replace dynamic read sets only after successful evaluation. Extra evaluation must not advance the history of unread `computed(previous)` values.
3. Return final public writes, dependency changes and ordered events in batches. Validate identity, versions, types and size before publishing as in section 4. Starting from zero, expect 10000 and 20000.
4. Count VM calls, host callbacks, state packets and bytes separately. With a warm cache, no extra effects and a single page, target one action call and at most one state reply. State crossings should remain constant from 1 to 10000 iterations. Account separately for cold reads, paging, synchronous callbacks and microtasks.

**Synchronous observations.** Existing JS `emit` may call a parent immediately. Make relevant writes visible first, dispatch on the same worker as required and refresh affected caches on return. Avoid blanket async delivery. Never hold conflicting Rust mutable borrows or recursively enter a VM that disallows it. Test controlled JS → Rust → JS call stacks with depth limits. Block unsupported mixed combinations before enabling them and retain supported JS behavior.

**Async boundaries.** After synchronous callbacks and ready microtasks, publish observable changes before waiting for external results. Resume tasks as new input turns. Never publish partial batches on failure or timeout. Measure queue time, script execution and host calls separately. Preserve the QuickJS 200 ms execution check and historical interruptions. Keep the budget fixed when measuring performance.

### 5.5 Mixed application test order

1. Rust parent → Rust child for the complete VM-free path.
2. TS/JS parent → the same Rust child for incremental control migration.
3. Rust parent → TS/JS child with explicit diagnostics identifying which dependency requires a VM.
4. Nested calls in both directions and existing script-only trees. Validate slots, context, rejection, async work, errors and teardown. Select one engine per root. Run QuickJS and V8 separately. Future engines use the same adapter contract.

## 6. Packages, tooling and migration

### 6.1 One public component for multiple consumers

Preserve [M12](m12.md) Cargo package ownership and [M17](m17.md) public exports. Consumers can compose templates and styles. Rust behavior compiles in the declaring crate with its dependencies, visibility and features. Register generated factories through the library build entry. Copying a dependency's script into an application would change the meaning of `crate::`.

Provide a static component table for pure Rust packages alongside existing static re-exports from `src/index.ts`. Merge both sources into one export table and reject duplicate public names. Reading a static index requires no VM.

```toml
[package.metadata.ruvue.components]
ClearField = "src/ClearField.rv"
```

Generate a real `views` module and component marker types at the crate root. Applications write `use kit::views::ClearField;` or `use kit::views::ClearField as EditorField;` and use `<ClearField label="Name"/>` or `<EditorField label="Name"/>` in the template. TS consumers continue to use `import { ClearField } from "kit"`. Local imports use `crate::views`. Register private components locally without exporting them. Prove ordinary Rust import resolution in M21 and open cross-package use in M23. Diagnose conflicts with existing `views` modules. Initially require explicit paths and avoid glob inference. Keep transitive dependencies private.

### 6.2 Build selection

| Reachable dependencies | Outcome |
| --- | --- |
| Static only | Existing path without a script session |
| Rust and static | Compile typed behavior. Strict native mode checks the whole reachable graph and excludes engines |
| TS/JS or mixed | Select one configured engine. Report the first requiring path if unavailable |
| Strict native with reachable VM behavior | Report `App → component → script` with source location and migration advice before building. No silent engine activation |
| Dynamic candidates | Use a finite declared candidate set. Reject strict native builds if reachability cannot be established |

Cargo resolves features before build scripts run. Native templates explicitly disable `ruvue` defaults. Check whether direct or transitive packages re-enable an engine through feature unification. Inspect normal and build dependencies and linked artifacts per target in an isolated application. Report CLI or test-only engine dependencies separately. Keep existing project settings and avoid changing historical applications through a global Cargo default flip.

### 6.3 Developer experience

- `ruvue check` performs structural and contract checks, then invokes Cargo checking on generated modules for full verification. Distinguish quick checks from verified Rust types. Map source file, UTF-8 byte ranges, template expressions, script items and expansion locations. Point the first error at author source. Preserve rustc codes, related spans and raw output.
- `context`, `inspect`, `exports`, `capabilities` and build JSON should explain package ownership, behavior kind, VM requirements and reasons, and cache invalidation. Cover duplicate names, unwritable targets, event mismatch, private imports, expired tasks, update cycles and missing engines.
- Support external `.rs` with ordinary Cargo, rustfmt, Clippy and rust-analyzer first. Provide mapped virtual Rust modules for inline code. Verify completion, navigation, rename and formatting round trips. Prioritize CLI diagnostics before editor extensions.
- Separate view updates from native builds using the [M14](m14.md) view document. Section 6.4 defines invalidation.
- Run native code and Cargo build scripts only for trusted projects. Metadata parsing must not execute components. Identify the execution boundary of full Cargo checks. Restrict host exports, resources and time for dynamic scripts. An engine alone provides no security boundary.

### 6.4 View updates and incremental Rust compilation

**With the same build configuration and set of compiled behaviors, a template or CSS edit must cause zero Rust compilations and zero links.** The view frontend still parses, checks and produces a versioned document. Development may restart the existing host to consume it. Preserving state in a running process requires separate tests.

| Edit | Work required |
| --- | --- |
| Text, node insertion, deletion or reorder, styles, themes or registered assets | Update the document and assets. Keep the host and behavior artifacts unchanged |
| First use of a registered field, switching getters or rebinding a handler | Check types and event signatures and reconnect the view. Report invalid bindings at the template location and keep the last valid view |
| Rust function body | Write only changed modules under stable package identities and incremental directories. Cargo and rustc determine actual recompilation. Relinking is allowed |
| Rust interface, dependency, feature or build configuration | Update affected contracts and dependencies, recheck consumers and record rebuild reasons |
| TS/JS script content | Update script and bindings within the existing engine and native dependency set. Added native dependencies change build configuration |

**Behavior artifacts** derive the field, getter and handler catalog from module declarations independently of the current template. Register entries with known boundary types. Project internal objects through methods that return displayable values. Template access is component-local. Public contracts still govern cross-component access. Evaluate only referenced entries and avoid copying state. Register available components in advance, including those absent from the current view.

**View documents** contain nodes, styles, text fragments, binding plans and required contracts. Validate versions and signatures on load and resolve names to indices once. Templates cannot inject Rust expressions. Report unsupported capabilities explicitly and record the gap. Never silently fall back to specialized code generation. Ship a companion view package or package a single file after linking. Keep view bytes out of `include_bytes!` inputs.

**Build boundary.** Split sources before Cargo. Extract Rust by module identity and script content, excluding template, CSS, script line numbers and source maps. Refresh maps and documents on view edits. Preserve timestamps for unchanged generated Rust. Avoid watching whole SFCs from build scripts that would recompile the application. Verify direct `cargo build` integration separately from the CLI. Isolate toolchains, configurations, source roots and targets to prevent stale artifacts across checkouts. Separate stable build directories from immutable distributable artifacts.

**M21 evidence and negative cases.** Warm one Counter, edit text, reorder nodes, edit external CSS, switch from `state` to a previously unused `doubled`, rebind a registered event, then enter an unknown name. Check updated behavior or a source diagnostic, zero rustc and linker invocations and an unchanged host hash. Next edit a Rust body and a signature separately. Record rebuilt units, dependency freshness, linking and first frame. Equal binary hashes alone cannot prove zero recompilation.

#### Reuse existing static compilation

The historical [static contract 1.0](https://github.com/zz-ai-creator/Ruvue/blob/58ecd65ccd854f35573c2358fb2dc80ce5af0652/docs/static-v1.md) covered 80 of 99 candidates with [53 cases](https://github.com/zz-ai-creator/Ruvue/blob/58ecd65ccd854f35573c2358fb2dc80ce5af0652/crates/ruvue-backend-slint/tests/static-v1.json). M7 moved initialization, derived values and user functions to the worker. Treat earlier script transformations as historical. Port the semantic checks to contracts, documents, events and view results without depending on generated Slint strings.

| Reusable part | Application and gap |
| --- | --- |
| [M8 frontend](../crates/ruvue-compiler/src/lib.rs) | Reuse component trees, spans, types, access, events, conditions and lists. Connect Rust declarations to the same checks. Inspection IR lacks execution data |
| [Ruvis static descriptors](../crates/ruvue-backend-ruvis/src/emit.rs) and [M16 styles](m16.md) | Reuse parent indices, resource tables, cascade, inheritance and style variants. Encode data independently of Rust function bodies |
| [M14 document encoder](../crates/ruvue-backend-ruvis/src/emit/development.rs) and [loader](../crates/ruvue-backend-ruvis/src/emit/development.inc) | Reuse style deduplication, version checks and host reuse. Add a separate Rust entry table and cover specialized paths such as named grids. The current loader assumes one document per process. Repeated in-process reloads require reclaimable ownership |
| [UiHost](../crates/ruvue-runtime/src/host.rs) | Retain input snapshots, revisions and patch publication. Separate behavior mounting from VM creation. Ruvis retains layout, input, paint and clocks |

A Windows probe of the existing development host informs the design. With a warmed native static view, three CSS edits and three literal edits gave median `tree` process times of 267 / 274 ms on the shared path and 2163 / 2163 ms on the specialized path. Ten calls used 1 / 7 hosts respectively. With a fixed TS script, changing the hierarchy, derived binding, click handler and style reused one host across five invocations per engine on QuickJS and V8, passing 30 steps in total. These measurements exclude Rust scripts, live in-process updates and rendering time.

### 6.5 Migration and rollback

Freeze a versioned baseline of the old execution path. Initially enable the new path explicitly and compare separate processes with the same inputs. Record and replay external effects to avoid duplicate writes or live service calls. Migrate repository fixtures before public library consumers. Keep one long-term implementation per standard component.

Suggested order is presentation, buttons, inputs and models, context and lists, timers, overlays and complex editors. Use reachable dependencies to determine VM requirements. Script counts only estimate migration effort. Before M26 existing TS applications can revert to the old path. Projects with Rust components can return to the last verified native release and lockfile. Restart the root and isolate caches when switching.

## 7. M20–M26 implementation plan

Each phase delivers reproducible examples, negative tests, capability queries, diagnostics, commands, locks and results. These are future acceptance criteria. Start with a minimal end-to-end path and grow shared mechanisms from each working example.

| Stage | Deliverables in order | Exit criteria |
| --- | --- | --- |
| **M20 Decouple sessions** | 20.1 Freeze behavior and performance. 20.2 Extract contracts, identity, events and publication. Wrap Session in a compatibility adapter. 20.3 Use handwritten Rust behavior in a memory counter | Create, update and destroy two independent instances without `ScriptEngine`. Reject late messages and discard failed batches. Preserve baseline behavior on both engines |
| **M21 First standard Rust application** | 21.1 Parse modules and external `src`. 21.2 Generate typed entries, markers and source maps from scripts and a separate view document. 21.3 Connect Cargo, CLI, desktop and scenarios | Alias, struct and external Counter versions agree. Call an ordinary crate directly. No VM dependency or bootstrap. Errors point to original lines and columns. A TS dependency in native mode reports the full path. Verify zero Rust compilation and linking for view edits under 6.4. Measure script body and contract changes separately |
| **[M22 Reliable updates and incremental execution for Rust components](m22-plan.md)** | 22.0 Baselines and counters. 22.1 Instance generations, transactions and view replacement. 22.2 Editor correction and controlled models. **Pause for review.** 22.3 Component invalidation. 22.4 Keyed list deltas and local planning. 22.5 Tasks and timers. 22.6 Review field-level optimization | First verify reordering, key reuse, stale input, rejection, rewriting and undo with Rust components. After the review compare with full evaluation for independent instances, payload size, planning scope and out-of-order results. Keep view edits free of Rust compilation and linking throughout |
| **[M22.7–M22.12 Scaling native Rust lists](m22-scaling.md)** | 22.7 Trace work. 22.8 Batch sibling permutations. 22.9 Validate layout caches. 22.10 Cull clipped subtrees. 22.11 Test windowing if needed. 22.12 Review results | Retain handles and editor history on compatible moves. Verify cache invalidation and scrolling frame by frame. Pause after 22.8, 22.10 and 22.12 |
| **M23.0 Rust by default · first priority** | Align scaffolding, Cargo dependencies, CLI selection and discovery. Make TS/JS explicit options | Build and run a fresh Rust app without a VM. Verify existing apps and both optional languages, then pause for review |
| **M23 Composition** | 23.1 Props, models, Emit and slots. 23.2 Context, public references and lifecycle. 23.3 Cross-package factories, aliases and component tables | A two-package native application exercises a controlled input and nested Dialog. Repeat rejection twice, traverse Tab both ways, remount and verify slot scope. Reject private imports. Use declaring-package dependencies with no VM |
| **M24 Script adapter** | 24.1 TS/JS parents using Rust children. 24.2 Existing setup, derivations, caching, async and timers. 24.3 Rust parents using script children and cross-language reentry | QuickJS and V8 separately pass section 5, existing script regressions and negative cases. Existing applications require no source edits. Measure crossings. Keep one instance and lifecycle record per component |
| **M25 Application scale** | 25.1 Reuse the same native components through public packages. 25.2 Combine 100 rows, overlays and editing. 25.3 Exercise large objects, undo and surfaces with a standalone timeline | Counter, Input, TodoList, Dialog and Timeline all run natively. Both script engines reuse the same components. Dragging avoids copying the entire collection. Frames never move through the VM. Publish comparisons and timing |
| **M26 Tooling and migration** | Validate diagnostics, editor support, caching, migration and rollback | Verify the Rust default and explicit TS/JS options. Preserve existing projects. Decide legacy removal separately |
| **[Deferred · M22.13–M22.18 Proposed runtime windowing](m22-windowing.md)** | 22.13 Interaction baseline. 22.14 GPU window timings. 22.15 Fixed-height text. 22.16 Buttons and tasks. 22.17 Explicit opt-in. 22.18 Review results | Preserve ordinary lists. Compare interaction, accessibility and frames under identical input. Evaluate memory, software and hardware separately. Pause after 22.14, 22.16 and 22.18 |

### 7.1 Initial M20 change sequence

1. **Record current behavior.** Freeze Counter, controlled editing, a keyed list and nested Dialog. Capture event order, lifetimes, view changes, engine calls and previous failures. Pin reference binaries. Preserve failure classification.
2. **Extract contracts.** Give queries and the backend the same frontend-produced public contract. Compare `exports`, `inspect` and positive and negative imports. Retain existing JS generation.
3. **Extract scheduling.** Separate queueing, input validation and batch publication from `Worker`. Define root creation, input, action, settlement and teardown operations. Encapsulate VM calls in the existing `Session`. Pass both engine suites before adding native behavior.
4. **Use a memory host.** Handwrite two Rust counter instances. Interleave events and exercise same-value writes, stale generations, failure and teardown. Verify targeted changes and no visible writes from failed batches. This step needs neither new syntax nor windows.
5. **Check dependencies before M21.** Core creation and updates must work without a `ScriptEngine`, JS source, Ruvis handles or serialization of entire state. Existing applications retain their path. Revert each change independently and keep component library migration separate.

**First architecture review at M21.** Pause syntax expansion if diagnostics cannot reach source, package composition requires JS startup or changing one field rebuilds the dependency graph. Fix generation and build boundaries first. Delay library-wide migration until M23 demonstrates independent composition. Keep existing projects on their current path until M24 verifies cross-language ordering.

## 8. Acceptance and evidence

### 8.1 Behavior and failures

Reuse the same inputs under the [scenario protocol](automation.md). For graphical scenarios cover light and dark at 1× and 2×. Compare tree, focus, accessibility, event payloads and order, geometry and pixels. Record pass, fail, untested or unstable reference independently.

| Fixture | Required evidence | Failure probes |
| --- | --- | --- |
| Counter | Instance isolation, increments, derived values, reset and remount | Misspelled field, wrong return type, conflicting borrows, alias collision |
| Input | Typing, undo, redo, read-only, disabled, acceptance, repeated rejection and stale replies | Missing versus `false/0`, rejected draft left visible, duplicate events |
| TodoList | State follows keys during insert, delete and reorder. Late tasks cannot affect recreated rows | Duplicate keys, late results, stale references and leaked subscriptions |
| Dialog | Initial focus, Tab wrap, Escape, backdrop, title references, nesting, projection and visibility restoration | Double close, lower-layer focus theft, wrong context and unverified screen reader claims |
| Timeline | Native objects, rapid seek, undo, task cancellation and release | Serializing projects per frame, stale handles and events after failure |
| Mixed components | Read after write, dynamic dependencies, previous value, synchronous parents, suspension, cancellation and errors | Dependency cycles, nonfinite values, VM interrupt, queue overflow and partial commit |

### 8.2 Performance and tools

M20 freezes environment, toolchain, dependencies, inputs, output hashes and raw samples. Match renderer, build profile, window, scale and cache conditions. Compare old QuickJS/V8, adapted QuickJS/V8, pure Rust and relevant mixed graphs. Report development and release, cold and warm starts separately.

- Extend the [performance baseline](performance.md) and `WorkerProfile` with process-to-first-frame latency, peak and idle memory, binary size, queue wait, handler time, transfer, presentation, binding evaluations and reuse, VM calls and bytes. Report whole-test transaction time separately from rendering time.
- Propose at least 30 interleaved process launches per configuration. Collect at least 1000 valid input-to-presentation samples before reporting P95/P99 for frequent interactions. Preserve failures, timeouts, cold starts and outliers. Set regression limits before candidate measurements using repeated M20 baseline variability and product budgets.
- Time check, compilation, linking and first interaction after changes to one CSS rule, template literal, binding signature, Rust function and dependency. Record rebuilt packages. Compare human and AI authoring on the same tasks using first build results, repair iterations, error location and total time.
- Use clean standalone applications for VM-free verification. Capture feature and target dependency trees, build and link logs, generated artifacts and startup counters. Include static dependencies in link analysis. Verify zero VM creation during startup, input and shutdown. A reachable dynamic script must fail in strict native mode.
- Full regression includes formatting, locked workspace tests, strict Clippy, standalone hosts, both VMs, real windows and supported GPU paths. Run core tests independently without Ruvis or JS engines. Report offline trees, screenshots and real screen reader observations separately.

### 8.3 Known differences to retain

- Single Dialog versus React at baseline differs by 56732, 212677, 21223 and 87138 pixels for light 1×, light 2×, dark 1× and dark 2× respectively. Separate agreement across engines from agreement with the Web. Keep the old results when a component change needs new samples.
- In nested dialogs, inner Escape returns to the trigger. Clicking the inner backdrop restores focus in the native outer dialog. React leaves focus on the document body. The following Escape and next click also differ. One independent five-frame capture at light 2× varied by 59991 pixels with a peak of one. Keep this alongside the stable run.
- Large Gallery runs have hit the QuickJS 200 ms execution budget. Twenty optimized Tooltip replays of 27 steps passed in one sample. Retain previous failures and denominators. Continue testing with that budget.

**Decision rule.** Success requires ordinary Rust components to build and run independently, existing scripts to reuse those components and developers to locate failures in their source. Performance claims, a new default language and removal of the legacy path require separate evidence.
