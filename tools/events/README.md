# Event integration checks

Use `--case CompositionTransfer --case PreeditModel --require-parity` to check
explicit focus changes during IME preedit. Moving to another eligible control
commits the pending text and sends compositionend before change and blur.
The text model sends its own input after compositionend. Lazy models wait for
change. Focusing the same control or a disabled target keeps preedit active.
PreeditModel covers explicit cancellation, normal commit and password privacy.
These scenarios exercise host input commands, not a system candidate window.

Run the same nested custom event scenario in the Rust development and static
hosts and in JavaScript and TypeScript on QuickJS and V8, shared and compiled.

```sh
python tools/events/matrix.py target/debug/ruvue.exe vendor/ruvis --case SyncDispatch --case SyncImplicit --case SyncRemount --case NestedDispatch
```

The E12 behavior matrix in the desktop Web gate runs 26 scenarios across 140 host combinations.
Eighteen Rust scenarios run in development and static hosts, including activation
through the current target, active item, event target and tag removal button.
Thirteen script scenarios run in both languages and both modes on each engine.
SyncDispatch, Keyboard, CompositionKeys, CompositionCancel and Form run in both groups. The core check compares the desktop command
with the expected scenarios, verifies every host combination and rejects
truncated, failed, extra or reordered steps without launching a host.
For these scenarios the desktop gate passes `--require-parity` to matrix.py.
Each case compares every host against its first trace, including all step
outputs, emitted event arguments and their JSON types. Unexpected diagnostics
fail the case. Build metadata and paths are checked separately. Keep this
option for scenarios that intentionally share the same observable results.

CommonClick checks a mouse release on blank space followed by a touch or
pen tap. Only the activation for the same pointer edge may consume a stored
click result. A canceled touch must leave the log unchanged, and the next
tap must activate exactly once. The original common-ancestor and removal
checks run before the device transitions.

The core gate also checks that the keyboard listener accepts a single
event and rejects the retired seven-argument signature. The desktop gate
checks Rust method bodies with the selected renderer. The legacy positional
call on WebElement must produce only E0599 at the call site. The positive
control uses a CustomEvent and the same compiler and renderer.

Each activation must produce `STPRBCTPRBAO` in SyncDispatch.
The first two semantic clicks advance the counter to two. Enter activates on
press and Space on release. Releasing outside the button leaves the counter
at four. Pressing and releasing inside advances it to five. Check both the
counter and the dispatch log after each key and pointer edge. The first custom
event is canceled and the second is accepted. The nested probe verifies that
canceling it leaves the enclosing event and its current target intact.


For the browser side, use Chrome and the pinned local Vue 3.5.22 bundle.
Choose fresh output filenames. The probes preserve the input traces.

```sh
python -B tools/events/web_sync_dispatch.py --browser CHROME --vue VUE_JS --out sync.json
python -B tools/events/remount_browser.py --browser CHROME --vue VUE_JS --out remount.json
```

The remount probe replays the clicks and mount checks in syncremount.json.
A retained detached DOM node still invokes its own listener. Only the fresh
connected node bubbles to the parent. A stale Ruvue host handle returns
WebError::Disconnected, checked by SyncRemount.rv. Neither path may redirect
an old call to the new node with the same ID. Keep the two traces separate.

Run the list focus, frame attribute, announcement and timing scenarios in both native hosts.

```sh
python tools/events/matrix.py target/debug/ruvue.exe vendor/ruvis --case ListFocusdiv --case ListFocusli --case FocusCommit --case FrameAttributes --case AnnouncementQueue --case BoundDuration
```

The list cases check the same tab order and naming with div and li. FocusCommit moves focus while a child dismissal changes its own props. It requires one dismissal followed by one focus callback even when the props change hook is empty. FrameAttributes reads attributes after rendering. AnnouncementQueue checks delivery to the host at 500 ms intervals and suppresses new announcements while focus is inside the list. It cannot confirm that a screen reader spoke the messages. BoundDuration changes a running animation from 1200 ms to 500 ms after 200 ms and checks for exactly one start and one end on the ancestor.

Each `joint.py` invocation writes a temporary Cargo package under `target`.
The renderer dependency and adapter source list determine the package name.
This keeps the default and expanded test binaries distinct when parallel
runs share a Cargo target directory. For a cache regression check, compare
the individual test names from concurrent runs with the two sequential
runs below. On Ruvis `3f0f58d` the default run contains 11 tests and the
expanded run contains 18.

Run from the Ruvue workspace with the candidate Ruvis checkout. Verified with
`3541092d1b3f2c6be0346c245751bec390e4855f`. The registry release 0.2.3 lacks
raw-input, activation-preview, edit-preview and motion-events revision 1.

```powershell
cargo build --locked -p ruvue-cli
python tools/events/joint.py vendor/ruvis --offline
python tools/events/joint.py vendor/ruvis --offline --drag --effects --empty --source-modifiers --selection --clipboard
python tools/events/matrix.py target/debug/ruvue.exe vendor/ruvis
python tools/events/matrix.py target/debug/ruvue.exe vendor/ruvis --case Boundary --scale 1.25
python tools/events/matrix.py target/debug/ruvue.exe vendor/ruvis --case Boundary --scale 2
python tools/events/matrix.py target/debug/ruvue.exe vendor/ruvis --case Direction
npm install --prefix target/m21/vue --ignore-scripts --no-audit --no-fund vue@3.5.22
python tools/events/auxiliary.py --browser "C:/Program Files/Google/Chrome/Application/chrome.exe"
python tools/events/boundary.py --browser "C:/Program Files/Google/Chrome/Application/chrome.exe"
```

Direction checks HTML directionality during the first frame callback and again
in a click listener. The anchor inherits RTL from its navigation container even
though its CSS direction is LTR. A nearer HTML LTR declaration wins on the
button. Rust setup can retain the document in `mounted` and look up the element
inside `tasks.after_frame`. The initial projection may still be unpublished
during `mounted`. Use CSS `:dir()` for styling that must apply on first paint.

The browser probe requires Python Playwright. It drives mouse movement and Tab in
plain HTML and a Vue template, checks trusted events, and compares the complete
recorded fields. The generated hosts use logical pointer coordinates and explicit
focus requests. The shared assertion across browsers and generated hosts is the
listener order. See `target/event-matrix` for per-run traces.

| Trace | Expected delivery |
| --- | --- |
| PC | Parent enters before child |
| L | Leaving the child for its parent keeps the parent entered |
| Q | Leaving the parent |
| FI | Child focus followed by bubbling focusin |
| BO | Child blur followed by bubbling focusout |

The matrix checks the engine, VM requirement, execution mode, action sequence,
and each assertion. Boundary, Pointer, Selection and Edit run on static Rust, Rust view,
TS and JS on both QuickJS and V8 with shared and compiled hosts. Keys and
Animation exercise the two Rust hosts. Hint exercises slot projection on the
four TS hosts and retains the 249/250 ms timer boundary. It tracks the active
hint in a shared model. A focus or pointer listener never receives an extra
visibility flag.

These checks do not establish OS-level pointer capture, IME behavior in a real
window, or synchronous cancellation from arbitrary script callback bodies.

## Clipboard preview

Use a renderer with the additional `clipboard-preview = 1` capability
(tested with `b7871b01c7e589390f48a9510fba649b94bae758`).

```powershell
python tools/events/joint.py vendor/ruvis --offline --clipboard
python tools/events/matrix.py target/debug/ruvue.exe vendor/ruvis --case Clipboard
```

All checks use an in-memory adapter or an adapter that refuses reads and writes.
The synchronous Rust listener can read paste text and stage plain text for copy
or cut. A staged write takes effect only when default processing is canceled.
The template checks cover notification, once, and cancellation. Queued script
methods do not receive system clipboard access or an editable DataTransfer.

## Primary activation

Run `python tools/events/activation.py --browser "C:/Program Files/Google/Chrome/Application/chrome.exe"`
and `python tools/events/matrix.py target/debug/ruvue.exe vendor/ruvis --case Activation`.
The browser probe compares five cancellation variants on real HTML and Vue buttons.
The native joint test checks both ordinary panels and buttons, including the
450 ms / 4 physical pixel boundary configured for the test. The template test
checks pointerdown.prevent, suppression of mousedown, the click count and timeout.
The Rust router dispatches dblclick after the second click. The template probe checks that the second press alone never dispatches
dblclick. See Propagation for ordinary clicks. This test does
not cover the control's default action after canceled pointerdown.

## Drawing and double activation

Ruvis 022d2b3 adds node-parent revision 1. Generated hosts walk from an anonymous
paint leaf to the nearest mounted element. The drawing fixture requests a pick
through its ID using the client coordinates and reads the result after a frame.
Use a new output directory for the Rust build trace.

```powershell
$env:RUVIS_PATH = (Resolve-Path vendor/ruvis).Path
python tools/check-rust-graphics.py target/debug/ruvue.exe target/graphics-proof
python tools/m35/pointer.py target/debug/ruvue.exe $env:RUVIS_PATH
```

## Auxiliary buttons

The Pointer scenario includes middle and secondary button presses through
`{"auxClick":{"point":[40,20],"button":1}}` (2 for secondary). The harness
injects both raw edges, with a flush between them. Chrome and Vue 3 compare
trusted dispatch, bubbling, cancellation and common targets at three scales.
The Rust joint test covers fractional coordinates and cancellation. The
scenario does not open an OS context menu.

## Context menu

Use `@contextmenu.prevent="menu(item.id, $event.clientX, $event.clientY)"`.
The standard listener runs on the logical event path. On Windows the secondary
release generates auxclick then contextmenu. Other targets currently request
the menu on press and still need desktop testing. Shift+F10 on press and
ContextMenu on release use the focused bounds center when the edge is not
canceled. The keyboard path reports button -1 and no physical pointer.
No system menu is opened by the test driver.

## Toggle tasks

```powershell
python tools/events/toggle.py --browser "C:/Program Files/Google/Chrome/Application/chrome.exe"
python tools/events/joint.py vendor/ruvis --clipboard --selection --offline
python tools/events/matrix.py target/debug/ruvue.exe vendor/ruvis --case Toggle
```

The browser trace checks Vue and HTML details and auto popovers. Details emits
only toggle. A close-open pair before delivery can produce open to open. For
popovers only opening beforetoggle is cancelable. The Rust queue keeps the
first old state, final new state and latest invoker. It drops tasks targeting
unmounted elements. Templates project oldState, newState and source.id.
Rust scalar bindings receive an empty string without an invoker. Script
handlers receive a null source in that case. The Popover case checks the
opening and closing button IDs on both events. Toggle checks details without
an invoker. Run both through matrix.py and compare popover.py with Chrome.

## Selection

```powershell
python tools/events/selection.py --browser "C:/Program Files/Google/Chrome/Application/chrome.exe"
python tools/events/matrix.py target/debug/ruvue.exe vendor/ruvis --case Selection
python tools/events/matrix.py target/debug/ruvue.exe vendor/ruvis --case SelectionDrag
python tools/events/joint.py vendor/ruvis --clipboard --selection --offline
```

From the end of a three-character string (ASCII, one supplementary code point,
one Chinese character), Shift+Left selects UTF-16 ranges [3,4] then [1,4].
ArrowRight collapses at 4 and Home returns to 0. For these keyboard edits,
nonempty selections emit select before selectionchange. Moving only the caret
emits selectionchange. Repeating Home at 0 emits neither. The native joint
test checks the UTF-16 offsets and propagation. The template scenario checks
selected text and listener order. With selection-events revision 1, dragging emits selectionchange during movement and select on release. A canceled drag does not emit select. Plain document selection dispatches only a non-bubbling selectionchange on the root.

## 当前联验记录

以下结果按复测批次记录。候选使用本地路径，公开发布的 Ruvis 0.2.3 尚不提供这些预处理接口。每次复测都应核对 CLI 输出中的 execution、engine 和 requiresVm。

| Ruvue | Ruvis | 已核实 | 未覆盖 |
|---|---|---|---|
| b839f78 | 3541092 | 基础 38 组 316 步。Boundary 在 1.25×、2× 各追加 10 组 100 步。Chrome 159.0.8154.108 与 Vue 3.5.22 三档轨迹一致 | 生成宿主比较监听顺序，未逐字段复核真实系统窗口 |
| 6dcd14e | 3541092 | 中文预编取消、提交、密码载荷脱敏及 UTF-16 选区 | 操作通过 Scene 编辑命令注入，未测试系统输入法候选窗口 |
| e3f2d95 | b7871b0 | Clipboard 10 组各 21 步。联合测试 6 项通过，包含读写失败、替代写入、取消、只读与密码。3541092 明确报告缺少 clipboard-preview | 不含系统剪贴板实写、脚本同步修改载荷、图片和文件 |

Rust 事件树在 UI 线程同步执行监听器选项和修饰符，业务调用随后按序进入相应宿主。Rust 入口不启动脚本引擎。组件插槽必须传递行键和监听器所属组件的实例版本，避免把事件发送给回收后重建的组件。旧的焦点和指针边界监听已移除，RVUI 拒绝旧绑定位。

Ruvis c64fb4d 的选区通知通过 9 项联合测试和 SelectionDrag 十组各 24 步。编辑器按逻辑节点合并，保留同帧往返，卸载后丢弃旧通知。普通文档跨叶反选和清空在原生层验证。未实测系统辅助功能操作和受控模型回滚。仅支持编辑命令的候选仍可运行 Selection 键盘用例。

## Rust 事件内核阶段复核

`cargo run --locked --release -p ruvue-runtime --example event_cost` 只计构建合成 click 和同步派发。每组预热 20 批，再记录 200 批，每批 256 次，先算每批平均耗时再取分位。Windows x64，基线 ed8fc46，候选将同一节点同一阶段匹配的第一个监听器存在栈上。其余监听器仍在回调前快照。调用用户代码时已释放树借用，嵌套派发、精确解绑与 once 语义不变。每个版本六个独立进程，逐轮交替启动顺序。下表是六轮分位值的中位数，单位为纳秒。

| 路径层数 | 总监听数 | 基线 P50 | 候选 P50 | 基线 P95 | 候选 P95 |
|---|---|---|---|---|---|
| 1 | 0 | 141 | 135 | 146 | 149 |
| 1 | 1 | 192.5 | 150.5 | 201 | 157.5 |
| 8 | 16 | 1309 | 736.5 | 1349.5 | 754 |
| 32 | 64 | 4810 | 2359.5 | 4988.5 | 2447.5 |

初测三轮基线的 32 层 64 监听器 P50 为 92980、4686、4685 ns。首轮异常在交替对照中未复现，原因未定。单节点无监听的 P95 从 146 增至 149 ns。数据不能推导端到端延迟、逐次长尾或 JS 性能。测量不含系统输入、生成宿主、业务调用、渲染与呈现。

本轮接入的模板字段和修饰符由 Rust 处理，静态和动态宿主共用派发逻辑。业务方法仍在队列内执行，尚不具备同步改变默认动作的权限。旧模板 click 与 dblclick、表单默认动作、跨宿主拖放和浮层、资源与观察器仍需独立验收。这份记录只覆盖已测路径。

### Control activation and click listeners

Run `python tools/events/matrix.py <cli> <ruvis> --case Choice --case InlineChoice --case Prevent --case Toggle`
with a Ruvis checkout that supports activation-preview. Choice and Prevent
register both `@click` and `@click.prevent.once`. The first activation invokes
both listeners and leaves the checkbox model or disclosure state unchanged.
The next two activations each invoke the ordinary listener and toggle the
control once. Toggle checks the independent state notifications. Run `python tools/events/choice.py --browser <chrome>` for the HTML and Vue
reference traces. Choice reads the provisional checked value during click.
InlineChoice repeats that trace using the A key to invoke currentTarget.click()
from a template, avoiding the built-in Space activation. The browser reference
also compares dispatchEvent(new KeyboardEvent(...)) against both input paths.
The host matrix here covers physical-style key events from the scenario runner,
not a script-originated KeyboardEvent.

Run the separate DispatchChoice case for worker-originated events. A plain
Event named click only notifies listeners. A cancelable MouseEvent activates
the checkbox before click listeners and cancellation restores its old state.
Dispatching a KeyboardEvent through the template then triggers click(), input
and change. The test checks model timing and a subsequent platform click. The Other button
dispatches WheelEvent and DragEvent objects named click. Both reach the click
listener with checked still false. Neither triggers input or change. The Rust
path snapshot supplies the activation decision from the original interface and
type, independent of writable JS properties or inherited button fields.

DispatchRadio compares the two live checked properties during click and after
rollback. It then selects B and clicks B again. The second click must not
produce another input/change pair. The change handler sees the new model.
The Vue 3.5.22 reference runs after mounting, just as the host invokes Run
from a separate user action. Dispatching in the same millisecond as listener
registration can trigger Vue's invoker timestamp guard on the second handler.
Run choice.py with Chrome and compare target/event-matrix/dispatch-radio.json.

The Inert case requires renderer capability inert=1. It checks an explicitly
inert subtree and a bound subtree, pointer exclusion, Tab order, restoration
and Enter activation in both Rust hosts and both script engines.
MaxHeight requires motion-max-height=1. It samples the following sibling at
the start, midpoint and end of a 200 ms transition in both directions,
and verifies that both transitionend events identify max-height. Endpoints
are numeric lengths. A separate toggle checks that none overrides the CSS limit immediately without a transition event.
Cancellation restores the previous state and suppresses input and change.
On success click and input see the old model, then the target change listener
sees the updated model. The browser probe also starts in the mixed state.
Native mixed-state rollback is covered at the Rust router level only.

The same browser probe checks a radio group against the Radio matrix case.
Selecting A, canceling B, reselecting A, selecting B and reselecting B
produce five clicks and two input/change pairs. The router also checks
separate form owners and removal of the previous selection during dispatch.
The host currently derives group identity from the lowered model group,
its keyed owner and the nearest form. This does not cover arbitrary dynamic
name changes or external form associations.

### Form dispatch

Run `python tools/events/form.py --browser <chrome>` and the matrix
with `--case Form`. Required text controls report each missing value via a
cancelable, non-bubbling invalid event. Canceling an invalid event skips
the default focus report for that field but still blocks submission.
The first eligible report receives focus. Enter activates the first submit
button in document order. A disabled default blocks the implicit action.
Read `$event.submitter.id` when there is a submit button, or
`$event.target.id` for invalid controls. IDs are authored element IDs.
The probes cover two submitters, ancestor capture, and canceled reset.
See FormOwner below for external owners. These probes do not verify navigation,
full constraint validation, formdata or the default reset of every control type.

### Text commitment

Run `python tools/events/commit.py --browser <chrome>` and
`python tools/events/matrix.py <cli> <ruvis> --case Commit`. Both probes
cover an Enter commit, repeat Enter without an edit, canceled Enter,
commit before blur, a programmatic write, editing back to the original
value and a textarea newline. Read the committed string with
`@change="commit($event.target.value)"`. The generated host tracks a
baseline and most recent user edit only for subscribed controls. The joint
editor test covers IME plus emoji, read-only rejection and reconciled edits.

The current projection excludes passwords. Programmatic replacement is
detected by comparing the final value with the last edit. Replacing it
and restoring the identical value between observations is indistinguishable.
Focus changes are observed at host synchronization points. This does not
establish coverage of every intermediate focus change within one batch,
form submission or delegated-only listeners.

Run `python tools/events/lazy.py --browser <chrome>` and the matrix with
`--case Lazy` to compare Vue with Rust, TS and JS. Text `v-model.lazy`
holds the draft locally through unrelated rerenders. The input observer
gets the draft while the model retains its previous value. A target capture
listener observes the old model and the bubble listener sees the write,
even if the listener appears before the directive in the template.
RVUI Bindings extension bit 5 marks a lazy editor and requires a change
listener. The existing event-capability requirements apply. This covers
scalar text inputs and textareas, excluding passwords, repeated editors
and component model modifiers.

### Ordinary clicks

Run `python tools/events/propagation.py --browser <chrome>` and the matrix
with `--case Propagation`. The first button records capture, target, parent
and root (1234). The second stops propagation at the target (15). In Rust
use explicit calls such as `@click="save()"`. The registry renderer 0.2.3
does not expose the required input hooks. Use `--ruvis-path` with a checkout
such as 022d2b3. For explicit roles use the newer checkout described below.

### ARIA and HTML activation

Run `python tools/events/aria.py --browser <chrome>` and replay
`--case Aria` on a renderer with element-behavior revision 1 (tested with dc384e3). The unindexed
div with role=button and the div with tabindex=-1 are skipped. Tab visits
Region, Custom and Native. Enter and Space on Custom have no click default.
On the actual button, both keys produce a single click. The last two
activations cover modifier forwarding and a primary mouse release on Choose.
The modified click in the host uses the explicit CLI input command, not
a system keyboard or a screen reader. The earlier 022d2b3 renderer gave
the unindexed div implicit focus and keyboard activation.

## Modal cancellation and close

Use Ruvis `2a188f07d4061deec4700fa4205fddae04ea1efd` with popup-events
revision 1. Run `dialog.py --browser <chrome>` and
`matrix.py <cli> <ruvis> --case Dialog`. The reference uses showModal()
and close() on HTML dialogs. The native fixture uses the current modal
projection. Compare each focus target and the final event log.

The ancestor captures cancel (A). The inner target prevents its first
request once (B) but still runs its other listener (R). A second Escape
allows close (C) and restores More. A third Escape closes the outer dialog
(O) and restores Open. Explicit closure adds only O. Neither event bubbles.
Only modal dialog roots receive these events. Anchored choice popups
retain a private dismissal action. These probes do not cover a persistent
closed dialog node, close task ordering relative to unrelated microtasks
or all cases of removal during dispatch.

### Anchored popups

Use `--case OverlayChoice` for the ordered placement host extension. The
popup chooses the seventh entry when neither horizontal side fits. Widening
the viewport selects the first entry. Narrowing it restores the seventh.
Switching to a single placement clears the choice, and replacing the list
updates the physical alignment. Both native modes check the returned index,
side, alignment and client origin. The geometry query also returns the
effective anchor and the shifted pre-snap rectangle for a single placement.

Use `--case ValueProperty` to compare explicit `:value.prop` assignment
with native reconciliation after input bubbles. Check refusal, acceptance,
rewriting, hidden line overflow and the distinction between an automatic
stack level and an explicit zero.

Run `dialog.py` as above and use
`--case AnchorToggle --case Submenu --case Overlay --case Hint` in the matrix.
AnchorToggle compares explicit Hide and Escape on a dialog used as a popover.
Each operation reports one non-bubbling toggle with oldState and newState.
Neither modal cancel nor modal close is expected. The legacy popup projection
still allocates a new root on reopening. Delivery of its closing toggle must
finish before destroying the routing path. This path has no persistent
closed target for cancelable opening or cross-remount once semantics.

The menu fixture uses actual buttons for keyboard triggers and tabindex=-1
for programmatic focus on menu items. The menu records dismissal separately
from choosing an item. The picker and hint listen to the closed state of
toggle. Their scenarios retain the existing bounds, focus and action checks.

## Form data

Compare `form.py --browser <chrome>` with
`matrix.py <cli> <ruvis> --case FormData`. The browser submits to a blank
local frame. The native host constructs the list locally and sends no HTTP
request. The first submit is canceled. Later submissions include the
activated button only. Two controls named tag produce two entries in
document order. The second is read-only. Disabled and unchecked controls
are omitted. The selected option contributes its value, not its label.

In [FormData.rv](FormData.rv), `@formdata="collect($event.formData)"` passes
a `FormData` argument to the Rust method. Its ordered string entries support
`get`, `get_all`, `has` and `entries`. [FormDataTS.rv](FormDataTS.rv) and
[FormDataJS.rv](FormDataJS.rv) take a method listener and read
`event.formData` with `get`, `getAll`, `has` or `entries()`.

The Rust router shares a mutable entry list throughout synchronous dispatch.
[FormMutateTS.rv](FormMutateTS.rv) and [FormMutateJS.rv](FormMutateJS.rv)
edit repeated keys at the form and read the result at the ancestor. Run
`matrix.py` with `--case FormMutate`. The browser test in `form.py` uses the
same edit function with native HTML and Vue, twice on the same form.
The ancestor must receive the same FormData object even if the first
listener kept only that object. On the second submit, mutating the retained
object changes its own entries and leaves the new submission untouched.
A Rust FormDataEvent handler edits form_data() synchronously. The worker
returns the updated entries before the next listener runs. A retained copy
cannot alter a pending submission after the callback returns. There is no file
upload, dynamic field-name binding or network submission in this path.
Treat entries as sensitive. The Rust Debug implementation reports a count
only. These fixtures use synthetic strings.

## Explicit form owners and validation

Run `form.py --browser <chrome>` and
`matrix.py <cli> <ruvis> --case FormOwner --case Form`.
FormOwner uses a required editor before its form, a second editor inside
that form owned by another form, an unresolved button association and
external submit/reset buttons. A literal `form="main"` associates a control
with the form whose ID is main. A missing target leaves it unassociated.
Association does not move the control in the event path.

A submit button with `formnovalidate` skips validation only for that
submission. A form with `novalidate` skips validation for all its submitters.
Enter in the external editor uses its owner's default submitter. Both
browser paths and the native scenario expect invalid on first, submit via
draft, submit via other-send, submit via save, then invalid on first after
reset. This test covers literal attributes and mounted controls. It does not
exercise dynamic reassociation or serialization of successful controls.

## Wheel input and default scrolling

Run `python tools/events/wheel.py --browser <chrome> --native-scale` and
`python tools/events/matrix.py <cli> <ruvis> --case Wheel --case Scroll`
at each of `--scale 1`, `--scale 1.25` and `--scale 2` for the native matrix.
[Wheel](Wheel.rv) cancels the first Ctrl wheel, permits the second pixel
wheel and holds Shift for a line wheel. Scenario coordinates and pixel
deltas are logical CSS pixels. Mode 1 preserves lines in the event. For
default scrolling the host uses the Ruvis desktop step of 36 logical pixels.
The browser comparison covers pixel input only. Page mode is rejected.

Chrome 159.0.8154.108 at process scale (devicePixelRatio checked) passed
HTML and Vue at all three scales. Keep the separate strict control without
`--native-scale`. With CDP device emulation the same injected 4/60 deltas
at 1.25x yield 3.2/48 in the event. Scaling injected deltas by DPR yields
matching event fields but a different default scroll. For deltaY 28,
scrollTop is 28/35/56 instead of 28/28/28. This check fails at 1.25x and
2x on both HTML and Vue. Do not use that result to scale native scrolling.

## Choice control values

Run `python tools/events/choice_value.py --browser <chrome>` and
`python tools/events/matrix.py <cli> <ruvis> --case ChoiceValue --case SnapshotChoice --case Choice --case Radio`.
The same five clicks check the default checkbox value, unchecking, explicit
radio values, repeated activation and switching to another radio. Each
[direct Rust listener](ChoiceValue.rv) also checks the target phase.
The separate SnapshotChoice case checks ancestor and target field offsets.

## Text input and model listeners

Run `python tools/events/before_value.py --browser <chrome>` and
`python tools/events/matrix.py <cli> <ruvis> --case BeforeValue`.
The same scenario drives HTML, Vue and the generated hosts. It checks
the previous value during capture, target and bubble, the cancellation
flag on a blocked first edit and the committed value after insert and delete.
The separate Rust joint test checks IME commit, Unicode and password redaction.

Run `python tools/events/editor_parent.py --browser <chrome>` and
`python tools/events/matrix.py <cli> <ruvis> --case EditorParent`.
The HTML and Vue probes buffer observations outside reactive state. Five
checkpoints compare the capture and bubble phases, model timing, a second
container with only a change listener, an unnamed checkbox with an explicit
value and a select. [Rust](EditorParent.rv) reads Event and the
typed fields. [TypeScript](EditorParentTS.rv) narrows the event at runtime.
The browser probe does not check reactive rerenders during capture.

Run `python tools/events/editor_once.py --browser <chrome>` and
`python tools/events/matrix.py <cli> <ruvis> --case ControlledOnce --case Controlled`.
The first probe uses real keyboard input in HTML and Vue. The listener on the
input runs at the target once, for A. After blur, refocus and typing B, the
editor commits AB. [ControlledOnce](ControlledOnce.rv) checks both commits,
the retained editor value AB and the unchanged application value A.
[Controlled](Controlled.rv) separately checks rejection by an active handler.

Run `python tools/events/component_emit.py --browser <chrome>` and
`python tools/events/matrix.py <cli> <ruvis> --case ModelInput --case InputVeto --case ReactiveCapture --case Lazy --case Edit --case Commit --case Choice`.
InputVeto checks a textarea where `@beforeinput.prevent.once` rejects the first keystroke without an input notification and lets the second update the model.
ModelInput checks insertion and Backspace in a text editor. The beforeinput payload matches the input operation. Capture sees the changed editor value and the old model. The ordinary listener sees the new model. The capture trace is buffered outside reactive state. See [Rust](ModelInput.rv) and [TypeScript](ModelInputTS.rv).
The eager setter runs on input, while the lazy setter waits for change. The generated host skips polling for a routed model to avoid a second write. For input.data, absent data is an empty Rust string and JS null. This test covers committed edits, not IME preedit, password access or arbitrary ancestor listeners.

Keep the separate strict `component_emit.py --browser <chrome> --reactive-capture` probe. ReactiveCapture writes directly to a rendered log during capture. Chrome 159 with Vue 3.5.22 shows `Title:` and `Log insertText:a:a/ insertText:a:/` on the first insertion where the native scenario expects `Title:a` and `Log insertText:a:a/ insertText:a:a/a`. The browser probe exits nonzero. Do not treat this case as cross-host parity. Ruvue queues worker updates and does not rerender between these two listeners.

Run `python -B tools/events/capture_checkpoints.py --browser <chrome>` to
trace the same Vue fixture on independent pages. The first run types a real
key through the browser. The second sets the value and calls dispatchEvent
in one JavaScript stack. Each trace records the live input and model at
listener entry, onUpdated and queued microtasks. This diagnostic distinguishes
a patch between callbacks from ordinary synchronous dispatch. Keep the
keyboard parity assertion above unchanged.

使用 `capture_checkpoints.py` 分别记录键盘输入和同步派发中的两次监听、
Vue 更新与微任务。对照原始输入值和模型值，不能用第二组替代键盘断言。

## Text controls and form reset

Run `reset.py --browser <chrome>` with the same Vue installation as
`form.py`. Replay `matrix.py <cli> <ruvis> --case Reset --case Authored`.
Reset checks the canceled first reset, the second reset clearing live text
while retaining both model values, and subsequent typing. Chrome 159 with
Vue 3.5.22 projects the lazy field again when the first model changes.
The host covers this within one form, preserving a focused lazy draft.
Authored checks explicit input and textarea defaults in the script hosts.
Run the same matrix with `--case ResetChoice --case CheckedDefault` to
exercise checkbox and radio reset with and without authored checked defaults.
The first case checks the model after resetting and reselecting the same
option. The second checks explicit defaults, silent reset and the next change.
The browser probe also records the corresponding single-select state.
These checks do not establish arbitrary component rerenders, array bindings
or native undo history.

### Single select

Run the Chrome/Vue reference and the ten native host configurations with

```sh
python tools/events/single_select.py --browser <chrome>
python tools/events/matrix.py <cli> <ruvis> --case BoundSelect --case ResetSelect --case SelectEvent --case SelectCapture --case SelectParent --case SelectValidity
```

BoundSelect covers a single select with a one-way `:value` binding.
The proposed option is available as `$event.target.value` during `input`.
Neither listener implicitly writes the source. If the input listener
replaces the bound value, `change` reads the resulting selection, including
disabled options and the empty string when no option matches.
If the bound value stays equal, an observed render change within the owning
component reapplies it before `change`. Otherwise the proposal survives through
the event and Ruvue restores the binding afterward.
Repeating the same key must propose the option again. The Rust fixture
also distinguishes an optional getter returning `None` (the last selected
option, otherwise the first enabled option) from `Some(String::new())`
(the option with an empty value). The JS and TS fixtures use string refs.
These scenarios use static, distinct options and a single selection.

Use `--case SelectRewrite` and `python tools/events/select_rewrite.py --browser <chrome>`
to compare three explicit parent updates with HTML and Vue. Each key must
produce one input followed by one change. The same trace checks both the
event target and the parent value after the update.

Run the same matrix with `--case SelectOrigin` for keyboard navigation from
disabled and unmatched values. The current option keeps its position even
when disabled. Arrows skip disabled destinations without wrapping. With no
match, Down finds the first enabled option and Up leaves the selection empty.
Home and End find the first and last enabled options.
For a collapsed list, PageUp and PageDown follow the Chrome 159 behavior
observed on Windows. Count three positions including disabled rows, then
continue in the same direction to an enabled option. If the boundary comes
first, use the last enabled option traversed or stay put if there was none.

`python tools/events/select_origin.py --browser <chrome>` compares 43 steps
with HTML and Vue 3.5.22. SelectOrigin buffers input records until change.
SelectRendered renders each record immediately. The keys are identical, but
the twelve change values differ because Vue repatches the controlled value.
The probe checks both traces and asserts that the input sequence is identical.

Run `python tools/events/select_scope.py --browser <chrome>` and the matrix
with `--case SelectScope --case SelectBubble --case SelectRebind --case SelectRoot --case BoundRendered --case BoundSelect --case SelectOrigin --case SelectRendered`.
BoundSelect and BoundRendered repeat the same arrow key. SelectScope checks
that a parent log update alone does not patch the child select. The parent
observes change during capture, then the child updates its own visible text.
SelectRoot places the select at the component root. ArrowDown and ArrowUp
must update its string model, skip the disabled option and deliver one input
and one change to the parent for each move.
The additional native popup scenario `--case SelectRootPopup` opens the
option list three times. Choosing the current option must leave the log
unchanged. The browser probe covers keyboard selection only.
SelectBubble records parent capture, the child's visible commit and parent
bubbling for one change. Capture and the child see b. After the child's
text update patches its controlled select, the outer listener sees a on
the same event. SelectRebind changes the bound value in the target handler.
The outer listener reads c for a matching option and the empty string for
an unmatched binding. The Chrome probe records event identity, phase, live
target value and trust at all three observation points. Neither scenario
establishes retention without a render.

The browser probe also runs SelectSilent. Both listeners append to a pending
log that the template does not read. ArrowDown selects Beta and then Gamma.
Clicking Show publishes the log and patches the bound value back to Alpha.
The log must contain exactly `Ib Cb Ic Cc`. This is an open native parity
case until retention and controlled rejection pass together.

For a single select with a string model, use `@input="input($event.target.value)"`
and `@change="changed($event.target.value)"`. Both events bubble and neither
is cancelable. Input sees the new option and the old model. The target's
v-model listener runs before the author's change bubble listener.
SelectCapture and SelectParent stop the first change in capture on the
control and its enclosing form respectively. Beta stays visible while the
model remains Alpha. The next change reaches the model.

ResetSelect checks that reset restores the authored Beta option silently.
ArrowDown skips a disabled option and selects Delta even if the model is
already Delta. SelectEvent also clicks Delta twice and checks that the
second click adds no notifications. The browser reference checks event order
and values. Native popup hit testing is exercised by the CLI scenario.
SelectValidity submits a required control before and after resetting to
the first empty option. Chrome and Vue report submit, invalid, submit even
though the model remains unchanged throughout. The final submit follows
keyboard selection of Alpha. The Rust validity projection (Selection tag 4)
uses the current option value rather than the displayed label.

These fixtures cover statically discoverable select descendants, one user
action per settlement, and no multiple selection.

Rebuild hosts for views using reset (RVUI Bindings bit 6, SelectAction tag 7)
or staged selection (bit 7, Selection tag 3, SelectAction tag 8).

## Pointer capture and drag source

Use the bundled Ruvis snapshot with `drag-events = 1` for the combined run.

```powershell
python tools/events/capture.py --browser $browser
python tools/events/transfer.py --browser $browser
python tools/events/autodrag.py --browser $browser
python tools/events/joint.py vendor/ruvis --drag --selection --clipboard
python tools/events/matrix.py $cli vendor/ruvis --case Capture --case Transfer --scale 1.25
```

Capture tests both implicit release after pointerup and explicit release during
pointermove. The inline currentTarget methods run synchronously on the input
thread. The separate capture modifier chooses a listener phase. Chrome 159 and
Vue 3 produced the same five snapshots in capture.json under target/event-matrix.
Carry, RowDrag and Marks retain their prior 9, 16 and 6 scenario assertions.

Transfer exercises a vetoed start and an accepted drop. The browser probe
uses real mouse input, text/plain and Escape. Compare lifecycle and data
permissions separately from move counts. Chrome can deliver several source
moves before entry. The native adapter currently emits its first target probe
at dragstart, then source moves for subsequent positions and release.
The joint test checks that a canceled start has no end, a rejected drop
reports failure, Escape has no drop, and a source write only affects one drag.

### Negotiated transfers

```powershell
python tools/events/joint.py vendor/ruvis --drag --effects --selection --clipboard
python tools/events/joint.py vendor/ruvis --drag --effects --empty --selection --clipboard
python tools/events/matrix.py $cli vendor/ruvis --case AutoDrag --case Data --case Transfer --scale 1.25
```

Ruvis d72a5d1 exposes drag-effects revision 1. The effects harness passes the
same offer between two independent scenes. Ctrl proposes copy, Ctrl+Shift
cannot request an excluded link and Shift proposes move. Only the final drop
can read the two payloads. This exercises the scene API independently of
the desktop window loop. The earlier 67bb1e0 transport can negotiate within
one InputTree. A boolean cross-window confirmation cannot identify a move.

Run `python tools/events/joint.py vendor/ruvis --drag --effects --empty --source-modifiers --selection --clipboard`
for the source modifier contract. With Ruvis a8a7fe3 (`drag-source-modifiers` 1)
the generated host reads the native sample for each dragstart, drag and dragend.
The joint test omits raw input hooks to rule out accidental use of a window key
cache. Cancellation keeps the last sampled state. Release uses the new state
even without a preceding move. Older hooks only know keys delivered to their
own window. Cross-window forwarding requires the new capability.

DragPoint checks the press, threshold crossing, target entry and release
at distinct positions. Run `python tools/events/dragpoint.py --browser <chrome>`
and compare against `--case DragPoint` at scales 1, 1.25 and 2. The first
dragstart uses the press position when the host observed that press.
The HTML and Vue probes check button, buttons, detail and client coordinates
on dragstart, dragenter, drop and dragend. They do not compare the count
of intermediate dragover events.

DragMods checks modifier snapshots on both sides of a same-window drag.
Hold Ctrl on entry, release it, then press Shift without another mouse move.
The target must propose copy, the final source drag must pass the Shift guard,
and both drop and dragend must report move. The second sequence checks Meta
on entry and Alt at release for link. Run with a renderer that provides
`drag-effects` and `drag-empty` using `--case DragMods`. These are Ruvis
operation preferences. The test does not assume all browsers use those defaults.

Data toggles a bound source on and off and tests target protection and a
confirmed move. AutoDrag tests authored link and image URIs and explicit
false. The image probe uses a checked-in SVG. Browser HTML, native image
files and selected text as automatic sources remain separate gaps.
Generated DragEvent methods, inline setters and direct router listeners
share the same permissions. Only dragstart can change the store. A
dragover listener can negotiate a drop effect but cannot read the payload. No OS drag protocol or file deletion is performed by these tests.

With Ruvis 872a25b (drag-empty 1), the two-scene test also distinguishes
an empty format list from an empty text/plain value and uninitialized from
explicit all. The earlier drag-effects transport requires a primary format
and only communicates the effective operation mask.

### Image event routing

Run `python tools/events/resource.py --browser <chrome>` for HTML and Vue,
then `python tools/events/matrix.py <cli> <ruvis> --case Resource`.
The browser replaces an invalid source in the same task, before delivery.
The native scenario waits for each request and checks a successful load,
a failed load and recovery. Both require capture before target, no bubbling,
the authored ID and a once listener that stays removed across source changes.
The browser also holds a shared response until one image switches to a
broken URL. Only the remaining subscriber receives the original load.
Run `python tools/events/joint.py <ruvis> --drag --effects --empty --clipboard --selection`
to test the generated worker with a blocking application loader. It checks
shared tickets, cancellation after the last subscriber leaves, late responses,
and picture invalidation when a handle changes row key or generation. This
uses an in-process transport and does not test HTTP connection cancellation.
The resources test also cancels a live transfer through the loader's cancellation
flag and checks one abort at capture and target, without error, load or bubbling.
A discarded image request does not generate a synthetic `abort` event.

### Window resize

Run `python tools/events/resize.py --browser <chrome>` and
`python tools/events/matrix.py <cli> <ruvis> --case Resize`.
[CSSOM View](https://drafts.csswg.org/cssom-view/#resizing-viewports)
fires an Event at Window when the viewport width or height changes.
After initial viewport setup, Chrome reports an Event without detail.
The native test changes only the physical scale, then width, repeats the
same dimensions and finally changes height. It expects two notifications.
The native source samples logical size after layout, so intermediate
dimensions within the same frame coalesce. The scenario tests the host
resize path, not an OS window manager.

### ResizeObserver

Use `python tools/events/observe.py --browser <chrome>` and
`python tools/events/matrix.py <cli> <ruvis> --case Observe` with
`layout-boxes 1` (d59f243). The Chrome probe runs separate processes at
1× and 2×, including a transform that must not change the observed size.
The host test changes scale without a logical resize, changes the border
width from 100 to 120 logical pixels, hides and restores the element and
disconnects. It checks every accumulated callback. Rust unit tests also
cover multiple targets, scoped cancellation and stale notifications.

Run `cargo run --release --locked -p ruvue-runtime --example resize_cost`
to measure the size index and in-thread delivery with synthetic integer keys.
The benchmark verifies callback counts, discards 20 warmup batches and
reports 100 batch averages. It excludes cold indexing, renderer geometry,
worker scheduling, projection and drawing. Windows x64 local P50/P95 in ns:

| Mounts | Observations | Changed | Rebuild each pass | Cached keys |
| ---: | ---: | :--- | ---: | ---: |
| 100 | 0 | no | 14/14 | 21/23 |
| 100 | 1 | no | 1332/1727 | 46/47 |
| 100 | 100 | yes | 4032/5642 | 4687/4791 |
| 10000 | 0 | no | 14/14 | 16/16 |
| 10000 | 1 | no | 120387/122225 | 50/62 |
| 10000 | 1 | yes | 119112/173375 | 225/300 |
| 10000 | 100 | yes | 124900/155887 | 4875/5112 |

The first implementation allocated a fresh hash table for every observed
frame. The retained index stores keys only for observed instances. It
checks mounted identity before every read and scans the ordered node map
when a key is absent or stale. Cold registration or churn can still scan
the whole mount set. The dense 100-of-100 case had a higher median.

### IntersectionObserver

Use a renderer exposing `intersection-geometry = 1` (tested with Ruvis
`2a691cd`). Registration fails explicitly without that capability. Run
`python tools/events/intersection.py --browser <chrome>` and
`python tools/events/matrix.py <cli> <ruvis> --case Intersect --case IntersectScroll`.
The browser probe checks edge contact, hiding, showing, disconnect and
scrolling an explicit root with a horizontal 10% margin at 1x and 2x.
The matrix verifies actual Rust static and RVUI execution and JS/TS with
both engines and both script hosts.

See `IntersectScroll.rv` for component-scoped Rust tasks and
`IntersectScrollTS.rv` for the corresponding `ruvue/host` import.
One observer tracks mounted instances within one window. Logical px and
percent margins are supported. A threshold crossing or a change in
intersection status queues a record. The worker drains records in frame
and registration order. The clock starts at the first observation frame.
The host retires a removed mount after its last possible notification.
A replacement with the same template id needs a new observation.

The renderer reports axis-aligned bounds and rectangular clips after
layout. This does not measure occlusion, rounded masks or painted pixels.
Visibility tracking, scrollMargin and delayed delivery are unsupported.

### Element scroll capture

Run `python tools/events/scroll.py --browser <chrome>` for native DOM
and Vue 3.5.22. Both wheel input and scrollBy move a nested anonymous
scroller, then attempt another scroll past its limit. Only the ancestor
has listeners. Capture receives scroll and scrollend, its ordinary
listener receives neither. Compare `python tools/events/matrix.py <cli>
<ruvis> --case Scroll --scale 1.25` at 1, 1.25 and 2. The candidate
renderer must expose raw input and scroll notifications.

The Rust handler in [Scroll.rv](Scroll.rv) explicitly requests
`$event.target.scrollLeft`, `$event.target.scrollTop` and
`$event.currentTarget.scrollTop`. [ScrollTS.rv](ScrollTS.rv) reads
the same values from the projected event. The offsets are logical
pixels sampled for dispatch. These are read-only snapshots. The native renderer settles a burst after 120 ms of quiet.
The browser comparison checks order and values only.

### CSS clock events

Run `python tools/events/motion_edges.py --browser <chrome>` to compare
DOM and Vue listeners. The probe pauses real CSS clocks and seeks them
across frame boundaries. It records event names, elapsed milliseconds,
animation or property names and the pseudo-element field. Run
`matrix.py <cli> <ruvis> --case Animation --case AnimationJump --case AnimationSkip --case AnimationCancel --case AnimationReduce --case Transition --case AnimationRemove --case AnimationDetach --case AnimationHide`
at scales 1, 1.25 and 2 with motion-events revision 1.

For three 100 ms iterations, frames at 110 and 210 ms report both
boundaries. Sampling directly at 250 ms reports only the 200 ms boundary.
Going straight to 350 ms reports completion at 300 ms without intermediate
iterations. This follows the [CSS Animations dispatch table](https://drafts.csswg.org/css-animations-2/#event-dispatch).
Removing an already completed animation does not issue a cancellation.
A 200 ms linear transition with a 20 ms delay reversed at 100 ms reports
80 ms of active time on cancellation and on completion of the reverse.
These probes exercise ordinary elements with an empty pseudoElement.

### Animation teardown

At 50 ms, removing the animated element delivers cancellation to its own
listener. Removing its section keeps the section on the event path but
excludes the still-mounted main element. Hiding the section keeps both
ancestors on the path. Restoring the section starts a fresh animation at
zero and emits one end at 300 ms. The browser probe checks cancellation
paths in the DOM and Vue. The native matrix also checks restart behavior.
`AnimationReduce` changes the motion preference while the animation is
running. The authored media rule removes the animation, and restoring
the preference starts a new one. The browser probe uses media emulation
with the same cancellation and completion times.

### Capture from an active pointer listener

Run `python -B tools/events/matrix.py <cli> <ruvis> --case ListenerCapture --case CancelEdit`.
The Rust capture fixture checks the pending owner, replacement and release, removal and remount, implicit touch capture, and cancellation followed by lostpointercapture. CancelEdit independently checks that a vetoed composition ends once without editing the value.

### Composed flag

Run `python tools/events/composed.py --browser <chrome>` after generating the reference with `tools/docs.py`. The probe captures browser-generated events and compares each observed value against the CLI registry. Chrome 159.0.8154.108 reported 64 distinct kinds, with 63 matching. A later Chrome 159.0.8154.113 run with an explicit viewport resize and Escape on a search input observed 65 of 69 event names. The composed flag matched for 64 of those 65. This compares one browser flag only. The strict probe exits nonzero for `submit`. Chrome set `composed` to true. The [HTML submission algorithm](https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#form-submission-algorithm) initializes bubbles and cancelable, leaving composed at the [DOM default](https://dom.spec.whatwg.org/#dictdef-eventinit) of false. Keep the discrepancy visible. The run did not observe abort, copy, cut or paste. The probe does not change the system clipboard. Raw observations are in `target/event-matrix/composed.json`.

Run `python tools/events/matrix.py <cli> <ruvis> --case Composed` to check click and toggle on the same disclosure in Rust, TS and JS. Composed describes the event flag only. Ruvue does not implement a browser shadow tree.

## Generated boxes

Run `matrix.py <cli> <ruvis> --case AnimationPseudo --case TransitionPseudo`.
The two decorators retain separate clocks. Listeners with `.self` on the
originating element receive the events with `::before` or `::after`.
Transitions include the interrupted and reversed opacity track.

The strict browser check in `motion_edges.py` writes `pseudo_edges.json`.
Chrome 159.0.8154.108 with DOM and Vue 3.5.22 reports 250 ms for cancellation
of the animation with a 200 ms delay at timeline time 250 ms. This fails the
50 ms active-time assertion from the
[CSS Animations dispatch table](https://drafts.csswg.org/css-animations-2/#event-dispatch).
The discrepancy also occurs during normal playback without seeking.
The transition cancellation is 80 ms on both sides. Keep both timing checks.

### Field contracts

Run `python tools/events/field_types.py <path-to-typescript/bin/tsc>` with
TypeScript 5.9.3. The test checks each listed field of every event against
the generated listener map with strict null checks. The local ToggleEvent
intersection supplies source where lib.dom omits it. The machine contract
uses fieldContracts plus per-event fieldOverrides. These describe interface
types. Consult projectedFields for the runtime binding subset.

### Declared component events

Run `python tools/events/component_emit.py --browser <chrome>` with Vue 3.5.22,
then `python tools/events/matrix.py <cli> <ruvis> --case ComponentEmit --case ComponentOnce --case ObjectOn --case NamedOn --case DynamicOn --case Middle --case Common --case Controls --case Guard --case Path --case Snapshot --case SnapshotChoice --case Implicit`.
Snapshot replays common.json with [Snapshot.rv](Snapshot.rv) for native Rust and CommonTS/CommonJS for the script engines. The Rust fixture uses a dynamic method reference, an explicit $event argument and a live Event between two scalar parameters. It checks phase, timestamp, path, target identifiers and the change in defaultPrevented during propagation. Rust Event controls execute within the listener. The path and current target expire on return. LiveParent.rv forwards an InputEvent to its direct subscriber, including synchronous beforeinput cancellation.
SnapshotChoice compares two checkbox activations with Vue. The Rust checkbox handler receives the live event plus a scalar checked value. Both ancestor listeners receive only their declared event. JS and TS observe the checkbox through event.target in all three phases.
Implicit presses Enter in a single-field form without a submit button. The Rust listener checks the event and an empty submitter ID. Script listeners check submitter === null and defaultPrevented.
Path checks target-first order through an anonymous parent, current index, fresh arrays, object identity within each callback and post-callback cleanup.
Controls compares the same template and 24 steps against Vue. It checks stopPropagation, stopImmediatePropagation, preventDefault, passive cancellation and a dynamic listener with two synchronous calls.
Guard repeats those steps with event predicates. [Rust](Guard.rv) uses inline controls and [TypeScript](GuardTS.rv) and [JavaScript](GuardJS.rv) use setup methods. For example:

```ts
function both(e: Event) {
    if (e.composed) e.preventDefault()
    if (e.defaultPrevented) e.stopPropagation()
}
```

The compiler recognizes whole sequences of zero-argument control calls in a template, a stable function declaration or a const arrow with a block body. Each call may have one `if` guard using an event boolean or its negation. Guards can read `bubbles`, `cancelable`, `defaultPrevented`, `composed`, `isTrusted`, modifier keys and keyboard `repeat`. The Rust router evaluates each guard immediately before the call. A passive listener cannot change `defaultPrevented`. No worker round trip is needed.
LiveControl tests a listener that changes component state and calls preventDefault in the same synchronous invocation. Control methods expire on return. An async continuation cannot cancel the original event. See LiveControl.rv, LiveControlJS.rv and LiveControlTS.rv.
DynamicOn uses pointerDown and pointerUp to exercise switching from an empty string to click, pointerdown and back. The independent capture listener fires once across all changes. The name expression accepts a string field. Rust dynamic calls use the common Event fields and target IDs. JS/TS method listeners accept Event and can narrow with `"clientX" in e` to access the dispatched interface's projected fields. DynamicOn checks coordinates, button and a null relatedTarget on both click and pointerdown.
Middle verifies that `@click.middle` projects button and clientY from mouseup and ignores a secondary click. The browser probe runs both templates with Vue and real Chromium mouse edges. Common compares capture, target and bubble snapshots with a programmatic Vue click. Component event names are still static. Run `python tools/events/dynamic_error.py <cli> <ruvis>` to check a successful binding followed by an invalid name. Every host must report the original attribute byte after a multibyte comment.
NamedOn checks TS and JS setup constants with a fixed set of keys. After Clear the next Pick must use the replacement handler and receive both payload values.
ObjectOn checks literal listener maps on declared events and native buttons. A method receives the complete component tuple. A zero-argument arrow explicitly discards it.
The child declares select and click. A bare method receives both emitted
arguments in order. An explicit call with `$event` selects only the first.
The child buttons also produce native clicks. Neither native click may
invoke the parent's declared component listener. The JavaScript child
uses a names-only array and the TypeScript child uses typed tuples.
An explicitly empty tuple remains a zero-argument contract. Rust methods
must match the full tuple or use an explicit call to select arguments.

### Pointer modifiers and contact lifetimes

Run the generated hosts against the local renderer with raw input support.
Repeat with `--scale 1.25` and `--scale 2`.

```sh
python tools/events/matrix.py <cli> <ruvis-path> --case PointerMods --case Contact --case ContactCapture
python tools/events/matrix.py <cli> <ruvis-path> --case Touch --case Fullscreen
python tools/events/pointermods.py --browser <chrome>
```

PointerMods changes held keys between press, motion and release. The browser
probe checks the seven physical mouse events in HTML and Vue. The final named
button activations exercise the scenario API only. Explicit modifier fields on
a named click override the held state for that action.

Touch uses the same contact samples across Rust and script hosts to check the
three touch lists, the original target after movement, cancellation and the
selectstart veto on a selectable text leaf. Fullscreen covers rejected native
entry requests without a display. The runtime window tests inject desktop
snapshots for entry, duplicate requests, refusal, resize and system exit.
Only a whole native window can be fullscreen.

Contact starts two touches, prevents the first default press, cancels the second
and reuses the first identifier for a pen tap. ContactCapture moves outside the
button and checks implicit capture. Each G marks capture, M motion, X cancellation,
U release, L loss of capture and C button activation. The expected sequence
GMGXLUL includes two distinct capture lifetimes. The pen then produces GULC.
These checks inject samples into the host. They do not establish hardware pen
support or browser parity for compatibility clicks following canceled touch input.


## Live Rust component listeners

Run `python tools/check-rust-library.py target/debug/ruvue.exe --composition`
with RUVIS_PATH set to the local Ruvis crate. LiveField.rv forwards the active
InputEvent and a String to LiveParent.rv. A parent can prevent beforeinput
before the editor commits. An input listener sees the committed value. A
component emit reaches its direct subscriber and retains the native event
type. It does not start a second DOM dispatch. The exported rustAbi.eventObjects
maps each forwarding event to the argument index and DOM interface. Keep
the payload scalar separate. A saved e.snapshot() is for later inspection.
The former snapshot parameter is rejected. The current worker port waits
for a reply per listener. Perform expensive work after dispatch.

### Controlled input and component notifications

Run `python tools/events/matrix.py target/debug/ruvue.exe ../Ruvis/crates/ruvis --case ControlledParent`.
Add `--case TraceLogin --case ComponentOnce` to check password model redaction and exact emission order across remounts in Rust, JS and TS. The parent verifies delivery separately from the test log.
ControlledField forwards the active input object and the new string. Its
parent checks that the model has already changed at each callback. An
ancestor outside the component listens for the separate native change on
blur. The TypeScript tuple is `defineEmits<{change:[event:InputEvent,value:string]}>()`.
The two shared script engines also have to reject a plain object with a
matching type string. Traces retain just the event type for an active event
argument. Other explicit arguments, including the scalar value, remain
visible to emission tracing. Use synthetic data with trace recording.

### Dynamic forwarding inside a component

Run `python tools/events/relay.py --browser <chrome>` and replay
`tools/events/matrix.py <cli> <ruvis> --case TypedRelay --case DynamicOn --case ControlledParent`.
The Vue 3.5.22 probe checks synchronous object identity, model values, a
vetoed edit, a separate native change on blur and a dynamic click listener
switched to pointerdown. The generated component resolves the event-name
binding in its own scope. The TypeScript listener receives the common Event
and narrows it before forwarding. The runtime checks the original interface
even if an author adds a type assertion. The Rust relay accepts Event and
retains the original event type and current target.

### Listener data and identity

Run matrix.py with `--case LiveDrag --case Data --case LiveStores --case FormData --case Clipboard`.
The first pair shares data.json. LiveDrag computes the data and requests a
move in the callback. LiveStores uses plain text and the scenario clipboard.
The form target replaces repeated entries and the ancestor reads the final
ordered values. Event wrappers do not transport native file paths.

Run relay.py with Chrome and compare `--case Path --case Snapshot`. An
event object and the nodes in its path keep their identity through the
phases of one dispatch. On the next event the old object has no current
target, phase or dispatch path. Event callbacks share one generated script
helper for script-only and mixed applications.

### Live Rust component records

See ControlledField.rv and ControlledParent.rv. A component may emit the original InputEvent followed by a named local record of owned scalar fields. Use a bare parent method with a matching record. The compiler checks names and scalar types, sorts fields by name and exports eventRecords. Nested or external records and automatic JS conversion of Rust records are outside this contract. A declared change listener consumes the component event. Undeclared beforeinput and input listeners fall through to the root. Only the native change bubbles to an ancestor on commit.

Run tools/check-rust-library.py with the CLI path and --composition for the separate Cargo consumer, including canceled edits and both native hosts. In a synchronous handler, getElementById and layout observer registration/read use the same document's reply channel. Operations that require reborrowing the native scene cannot run through this channel. Observe and IntersectScroll still target the retired observer API. Keep their original assertions separate from the viewport-only Intersect test.

Run `python tools/events/matrix.py <cli> <ruvis-path> --case ToggleRelay --case PressRelay` for Rust listener sequencing and model presence. ToggleRelay starts with a scalar call, forwards the original PointerEvent to the parent and checks cancellation in the final call. Run with `--case CancelEdit --case CancelMove` against a renderer exposing composition-start and drag-move-preview to exercise native cancellation before the default action.

### Listener projection and accessibility

Run `python tools/events/matrix.py <cli> <ruvis-path> --case RepeatedSlot --case OptionalName --case OptionalRange` with a renderer supporting `unnamed-separator=1`. RepeatedSlot projects a named slot into two conditional outlets and checks the caller's click handler. OptionalName checks distinct label references before and after an unnamed separator. OptionalRange checks the actual inspection records for omitted attributes, explicit zero, a fractional value and reset. Each fixture runs in both Rust hosts.

For the listener document microbenchmark run `cargo test --release -p ruvue-runtime --test event_target measure_listener_document -- --ignored --nocapture`. Index maintenance, reordering, ID lookup and a last-match selector scan have separate distributions. These timings exclude cross-thread delivery and rendering.

The Controlled example in `tools/host-api.py` exercises an ordered terminal click that focuses the editor and inserts text. The script must observe the requested text and the rendered value must return to the controlled value. The UI thread cannot wait synchronously on a worker already waiting for its accepted Web operation. A sole terminal input notification with no remaining propagation or default action is delivered with its event frame in the ordered queue. Listeners that still need a synchronous decision cannot use that queue.

### 图片组件的原生事件

用 `--case ResourceParent --case Resource` 连跑组件透传和直接绑定。两者共用 `resource.json`，依次加载有效、缺失、有效资源。祖先捕获可见，普通祖先监听不得收到冒泡，目标的 `@load.once` 只执行一次。Rust 组件将 `:alt` 和 `:src` 都投影为字符串。直接透传的相对图片路径按提供该值的调用文件解析，组件自己的字面路径仍相对组件文件。失败时非空替代文字参与绘制，资源恢复后由图片替换。事件断言不覆盖浏览器缺图图标或像素布局。

### 脚本主动派发与可选注入

用 `--case Dispatch --case OptionalInject` 运行。Dispatch 分别从宿主模块及 defaultView 创建事件，检查大小写、目标路径、被动监听、移除、嵌套、once、AbortSignal、取消和派发后释放。OptionalInject 在两个 Rust 宿主分别检查独立实例、插槽提供者、动态更新和显式 false 覆盖。

### Native choices and paint

Run `matrix.py` with `--case BoundRadio --case BoundCheck --case SwitchInput` to exercise controlled rejection, activation, change delegation and event target fields. In Rust inspect `e.target().r#type` for the native checkbox/radio type. In a JS or TS choice listener read `e.target.type`. An accessibility role of switch does not change the checkbox event type.

Run `python tools/events/indicator.py <cli> <renderer>` with native-indicator revision 1. The test compares both states across roles at three scales and checks that appearance:none leaves semantics intact. Run `python tools/events/borderfade.py <cli> <renderer>` to check both Rust hosts for transitionend and intermediate pixels when the initial color comes from a border shorthand.

## Physical keyboard location

Run `python -B tools/events/key_location.py --browser CHROME` and
`python -B tools/events/matrix.py CLI RUVIS --case Keyboard`.
The browser checks both edges for ShiftLeft, ControlRight, NumpadEnter
and ArrowLeft using the same expected positions as the native, JS and TS
listeners. The scenario also covers an input without a physical code.
Rebuild the application and all prepared libraries together when the
keyboard projection changes.

## Script dispatch into templates

Compare Vue keyboard modifiers with `python -B tools/events/key_filters.py --browser <chrome> --vue <vue.global.prod.js>`.
This uses the local Vue 3.5.22 compiler in an offline page. The Rust integration test
`vue_keyboard_names_and_aliases` consumes the same cases from
`crates/ruvue-runtime/tests/key_filters.json`. Synthetic keys exercise names
that hardware may never send. Keep the trusted keyboard scenarios as well.

Run `python tools/events/matrix.py <cli> <ruvis> --case KeyNames --case TemplateDispatch --case DynamicDispatch --case MixedOrder --case Dispatch`.
Run first checks a synthetic Ctrl+Enter against a different key and an extra
Shift modifier, then checks Shift+middle against Shift+left. Only the matching
keyboard event is canceled. The template and platform paths use the same
Rust guards. Run then dispatches an untrusted, cancelable click on Inner.
The ancestor captures it, the target template cancels it with `.prevent.once`,
and the listener added from inside Run checks object identity. The false
return is observable before Run exits. Run then dispatches two Space keyups.
The pre-canceled one skips the guarded click. The other synchronously
dispatches an untrusted PointerEvent with pointerId -1 on Inner before
the keyup dispatch returns. Clicking Inner through the host then
runs only the ancestor capture. Both paths consume the same once token.
Dispatch separately checks case sensitivity, nested dispatch, abort, passive
listeners and listener list changes during propagation.

DynamicDispatch exercises a native click before a synthetic click, then
replaces the dynamic name twice. A consumed once listener stays consumed
until the binding changes.

## Single-line editor keys

Run `python tools/events/single_arrows.py --browser <chrome>` and
`python tools/events/matrix.py <cli> <ruvis> --case SingleArrows`.
On Windows Chrome, an unmodified down arrow moves to the start of a
readonly input and to the end of an editable one. Shift preserves the
anchor for both. The scenario distinguishes a collapsed start from a
collapsed end by selecting one character in the opposite direction.

## Component timer actions

Run the matrix with `--case TaskParent` for rust-view and static-rust.
Use `--case TimeoutAction --require-parity` to check the HTML timer nesting
floor, cancellation and a new input starting a fresh chain in both Rust hosts.
`tasks.after_action("spin", 100, "repeat")` schedules a one-shot action on
the mounted instance. The action takes no caller-supplied arguments. It can
read current props, emit to the parent and schedule itself again. Unknown or
event-dependent actions return `TaskError::Unavailable` without replacing
an existing timer. The fixture also checks cancellation and unmount.

### Mixed listener order

`MixedOrder` registers a programmatic listener for each of two names after
mounting a dynamic template listener. Dispatch first yields template then
programmatic (`TP`). Changing the name creates a new template registration
after the existing programmatic one (`PT`). Switching back must still yield
`PT`. Repeated calls to add the same function must not duplicate it. The
trailing minus checks the synchronous cancellation result on every dispatch.

### Script listeners across physical handle changes

Run `python tools/events/rebind_browser.py --browser <chrome>` with the local Vue 3 fixture,
then `python tools/events/matrix.py <cli> <ruvis-crate> --case Rebind --case RebindDynamic --case RebindOnce --case RebindDialog`.
The matrix disables native reordering for these scenarios, forcing a physical
rebuild when a preceding sibling appears. The same DOM target (`S`) must retain
its template listener (`T`) and its script registration (`L`). Removing the script
listener leaves `ST` and registering again restores `STL`. Use `RemountPath`
separately to verify that a new instance with the same ID is distinct.

RebindDynamic switches the template event name after registration. The first fire
runs the once handler, template and programmatic listener in order (`FTP`).
After switching, the surviving programmatic listener precedes the new template
listener (`PT`), including across sibling insertion. RebindOnce uses physical
pointer edges to verify static and dynamic Rust once handlers on a nested target.
Only removal and remount may reset both handlers and change the target ID.
RebindDialog inserts a sibling before an open native dialog. The first Escape
must be prevented exactly once. Only the second closes the dialog and emits close.

### Range and optional link targets

Run `python tools/events/matrix.py <cli> <ruvis-crate> --case RangeInput --case OptionalLink`.
The range scenario covers Rust, JS and TS. The optional link uses Rust
getters on both Rust hosts. It cycles from a missing address to an empty
address, to a fragment with negative tabindex and back. Check keyboard
activation, sequential focus, pointer focus, the live cancellation flag
and the observed href separately. No external navigation is performed.

Run `matrix.py <cli> <ruvis> --case PlatformListener` for JS and TS on
QuickJS and V8 in both script hosts. A platform click crosses imperative
capture, template and imperative target listeners and template bubbling.
The second click checks once removal and passive cancellation. Typing x
must leave the editor empty and skip the next beforeinput listener.
Typing y must reach that listener and produce exactly one input event.
The captured target, currentTarget and composedPath entries must be the
same objects returned by the root document. The retained event loses its
currentTarget, phase and route after dispatch. Mount identifiers cross
the worker boundary as decimal strings to preserve all 64 bits.

Run `python tools/events/platform_listener.py --browser <chrome>` with
Playwright installed. It reuses the JS listener bodies and all 14 steps
against native HTML and Vue. Both must match the five expected logs.
The checks include Event identity, read-only fields, redispatch during
an active callback, and reuse of a canceled event after dispatch.

Run `cargo run --locked --release -p ruvue-runtime --example event_cost -- --script-path`
to include per-listener field projection and logical path serialization.
Compare matching depths, listener counts and build profiles. Times exclude
worker transport, JS execution, layout and painting. Omit the flag for the
original dispatch-only measurement.

Run `python tools/events/matrix.py <cli> <ruvis-path> --case PaintOrder`
on both Rust hosts. A focused relative button rises above its siblings.
Tab and Shift+Tab must still follow source order. Enter and Space each
activate exactly one button. Keep the z-index rule enabled when comparing
renderers. This scenario does not exercise overlapping pointer hits.

The Dispatch scenarios also construct a PointerEvent named ink through
document.defaultView. The ancestor must receive that same object, see the
MouseEvent and UIEvent prototype chain, and cancel dispatch. PlatformListener
checks pointer and editing event types on actual platform callbacks.

Run `python tools/events/matrix.py <cli> <ruvis-path> --case MenuDelegate`
on the two Rust hosts and both script engines in shared and compiled modes.
The menu observes bubbling clicks without becoming a Tab stop. The test reads
the authored role using either case of the attribute name and checks that a
button with no role attribute returns null. A final pointer move focuses the
negative-tabindex item without activating it. The focus assertion runs after
the native callback returns.

Run `python tools/events/menu_focus.py --browser <chrome>` to compare the Vue
handler in Chromium. The pointer listener requests Delete, Copy, Delete and Delete again, then
attempts to focus a disabled button and a hidden button. Each immediate read must identify the last eligible target. Both blur and
focusout must see no named active control. Both focus and focusin must see
the incoming one. Repeating Delete must produce no new focus events. The browser also records
the focus sequence. The host matrix checks immediate reads and the final
focus without claiming that nested focus events run in the same order.

Run `python tools/events/matrix.py <cli> <ruvis-path> --case ModalFocus --case DetachedFocus`
and compare with `modal_focus.py --browser <chrome>`,
`detached_focus.py --browser <chrome>` and `detach_sequence.py --browser <chrome>`
in this directory. ModalFocus needs
renderer capability `focus-eligibility=1`. It checks two rejected focus
requests during one key activation in a nested modal. The first Escape is
canceled by the host fixture. Subsequent Escapes restore the two openers.
The browser probe isolates the two accepted closes. DetachedFocus retains
a reference across removal and replacement under the same id. Only a newly
queried element can receive focus after remount. Enter and a pointer click
then remove the focused button in separate mounts. Focus must clear both
times, with no extra focus notification on the following Check button.

Run `redirect_focus.py --browser <chrome>` and
`python tools/events/matrix.py <cli> <ruvis-path> --case RedirectFocus`.
Alpha asks Beta to focus. Each round redirects to Gamma from a different
event. The expected traces are `aczo`, `aocz`, `aobdxcz` and `aobidxcz`.
Alpha logs blur/out as a/o, Beta logs focus/in/blur/out as b/i/d/x and
Gamma logs focus/in as c/z. This checks ordering between events, without
assuming that the worker can reenter a running handler.

Run `python tools/events/matrix.py <cli> <ruvis-path> --case MenuRole --case MenuAttributes --case FormData`.
MenuRole cycles the same button through plain, checkbox and radio menu items
and back. The harness checks the role and distinguishes an omitted checked
state from false. MenuAttributes reads the button name and value from an
ancestor click listener before and after a binding update, then checks the
difference between an empty value and a missing attribute.

Run `python tools/events/matrix.py <cli> <ruvis-path> --case OptionalForward --case CollectionHost --case OptionalInject`.
Both Rust hosts exercise optional prop forwarding through a wrapper, a typed
pair list passed down through props and injection, a list returned through
an emitted event, and a new component reading the resulting state. Empty
lists remain distinct from omitted inputs. The test includes commas, Unicode,
multiple groups and repeated keys.

For Rust-only measurements, build `cargo build --locked --release -p ruvue-runtime --example event_cost` on each revision and keep both executables.
Run `python tools/events/router_cost.py BEFORE AFTER OUTPUT.json`.
The report includes the executable hashes, three alternating trials, and
P50/P95/P99 of 256-dispatch batch averages. The script-path case measures
argument preparation only. It excludes VM execution and host transport.

Use `--mode script-path --mode detached` to compare connected and detached
element paths with the same listener densities. Both executables must accept
`--script-path --detached`. Detach the root before warm-up while retaining
its descendants and listeners. The full path still reaches the local root,
but excludes Document and Window. This measures projection during dispatch,
not the cost of removing or mounting a subtree.

用 `--mode script-path --mode detached` 对照连接和断开文档后的脚本路径。
预热前切断根节点与文档的连接，保留子树与监听器。计时不包含卸载或重挂。
检查 `detached_script_path_keeps_its_boundary_and_refreshes_both_columns`
以验证断开标记、标识转义、挂载实例精度和回调中的身份更新。

### Declared component listeners and cancellation

Run `python tools/events/matrix.py <cli> <ruvis> --case ComponentOnce --case ComponentEmit --case RelayModifiers --case ConditionalRelay --case InlineClick`.
The first two cases exercise component payloads and remounts in Rust and both
script engines. `RelayModifiers` forwards a live pointer event through a Rust
component. On the first activation the listener sees default prevention, the
ancestor receives no click and the child stays selected. On the second
activation the once listener has expired, the ancestor receives one click
and the child toggles. `ConditionalRelay` skips the first emission and verifies
that it neither cancels the native click nor consumes the once listener.
`InlineClick` checks Space release and capture-time
cancellation. The backend test `component_payloads_win_over_native_names`
rejects cancellation modifiers on data-only emits even when the name matches
a native event.

### 组件声明与取消

同名组件事件优先于原生根节点透传。`RelayModifiers` 验证首次点击时父监听器
可观察到取消，祖先收不到点击，子组件保留选中状态。第二次点击时一次性监听器
已经移除，事件冒泡一次，子组件切换状态。`ConditionalRelay` 验证子组件首次未发送事件时，
原生点击正常冒泡，父级的一次性监听器保留到真正发送时。
`InlineClick` 验证在空格键松开时
激活，以及捕获阶段取消后跳过激活。纯数据事件使用取消修饰符会得到编译诊断。

### Native tab buttons

Run `python tools/events/matrix.py <cli> <ruvis> --case TabDelegation`.
A `button role="tab"` keeps HTML focus and activation behavior. The list
observes bubbling focusin and click events with the button as target.
Enter and Space activate the focused button without changing authored
selection. The scenario checks true, false and omitted selection before
and after activation in Rust, JS and TS. The component owns arrow-key
routing and roving tabindex.

原生标签按钮保留 HTML 按钮的焦点与激活行为。列表通过冒泡的 focusin 和
click 获取目标按钮。用例在 Enter 和空格激活前后分别核对选中、未选中和
未指定三态。方向键与焦点顺序由组件管理。

### Checkbox activation cost

Use `python tools/events/router_cost.py BEFORE AFTER OUTPUT.json --mode checkbox --runs 6`
with two release builds of the `event_cost` example that support `--checkbox`.
Each sample activates a real Router checkbox. Only click listeners are registered.
The measurement includes the checked-state change and the decision to dispatch
input and change. It excludes the renderer, VM, Worker and model binding.
The timing measures batch means, not allocation counts. Run
`cargo test -p ruvue-runtime --test standard_events activation_guard` to check
disabled controls, recovery from unwinding and dynamic observer registration.

复选框基准只注册 click 监听器，计入预激活、状态切换和 input、change 通知判断。
批平均耗时无法直接推算分配次数。回归另测禁用控件跳过预激活、监听异常展开时
恢复原值和不确定状态，以及在 click 和 input 回调里新增下一阶段监听器。

### Desktop listener startup and hot reload

Windows PowerShell 5.1, with `$cli` set to the absolute path of a matching
executable and `RUVUE_DEV_ROOT` and `RUVIS_PATH` set to the source roots:

```powershell
./tools/check-rust-watch.ps1 -Binary $cli -Saves 8
./tools/check-rust-watch.ps1 -Binary $cli -Mixed quickjs -EventBinding
./tools/check-rust-watch.ps1 -Binary $cli -Mixed v8 -EventBinding
```

Run sequentially. In the first probe, check the final Increment action as
well as revision acknowledgements. In each mixed probe the same window should
report Send 3 and Received 4 after removing and restoring the listener.
Desktop and offline hosts must connect the synchronous listener port
before mounting because callbacks capture that port at registration.

Windows 实窗按顺序执行这三项。连续保存后必须验证实际点击更新，不能只统计
修订确认。混合宿主在同一窗口移除并恢复组件监听，最后应为 Send 3、Received 4。
桌面与离屏宿主都在首次挂载前建立同步监听连接，避免已注册回调持有空连接。

### Checkbox and radio allocation probe / 复选框和单选框分配探针

Run `python -B tools/events/allocations.py` from the repository root. Add
`--offline` when the Cargo cache includes stats_alloc 0.1.10. The isolated
manifest and lock live under target/event-allocations. Each row counts a
whole batch of 1,000 activations after one warm-up. The root listens for
click alone, cancels click with notification listeners installed, or accepts
click with both input and change listeners. The none row has no listeners.
No Worker, JavaScript engine, renderer or window participates.

从仓库根目录运行上述命令。探针在忽略区单独构建，不改变工作区依赖。
每行统计预热一次后的 1000 次完整点击，分别验证无监听、仅监听 click、
取消并回滚、正常派发 input 和 change。分配次数和字节均为整批合计，
仅包含 Rust 事件内核及测试回调，不含脚本、窗口或渲染。

Radio cases use two siblings at depths 32, 33 and 96. The switch case
alternates targets and expects 1,000 input and 1,000 change callbacks.
Cancel and repeat expect neither. Both siblings are checked after warm-up
and after the measured batch.

单选框在同一父节点下使用两个同组目标。radio-switch 交替点击两项，
radio-cancel 每次取消切换，radio-repeat 重复点击已选项。后三种场景均监听
click、input、change，只有切换成功时才应触发后两种事件。

### Disabled controls / 禁用控件

`choice.py` checks a real pointer click on a span inside a disabled button,
click() on each element and dispatchEvent on the span. Compare against
`disabled_button_truncates_user_clicks_but_not_synthetic_dispatch` in
the runtime tests. Only the pointer case stops before the disabled ancestor.

禁用按钮自身的 click() 不触发监听。子元素 click() 和直接派发经过完整祖先链，
指针点击则在禁用按钮前停止。浏览器用例和 Rust 回归都检查捕获与冒泡。

### Nested modal focus / 嵌套模态焦点

Run `python -B tools/events/matrix.py CLI RUVIS_CRATE --case BackdropFocus --case Modal`
with `backdrop-focus=1`. The Rust fixture checks that the inner backdrop never
briefly refocuses the outer trigger, the cancel listener can read empty focus,
and subsequent Tab and Shift+Tab stay inside the outer modal. The original
script fixture retains its nested focus restoration assertions.

`BackdropFocus` 验证内层遮罩清焦与同步取消，`Modal` 保留原有的内层回焦断言。

### Raw pointer dispatch / 原始指针派发

Run both joint configurations above. At 1×, 1.25× and 2×, `raw_edges` checks
that a listener reads the committed 64×64 logical box during pointerdown,
the scoped scene borrow ends when dispatch returns, and a default-action
observer cannot clear cancellation or override the listener's capture request.
The joint fixture uses the layout fallback. Run `ClientRect` for transformed
geometry and `RangeInput` for default drag capture without a listener request.

两组联验都检查三档倍率下的逻辑尺寸和派发后的借用释放。宿主默认行为只能在
监听器未请求捕获或释放时补充捕获操作。独立夹具覆盖布局回退，变换后的客户区
坐标由生成宿主的 `ClientRect` 验证，滑块默认拖动由 `RangeInput` 验证。

### Synchronous geometry and frame updates / 同步几何与帧更新

Run `python -B tools/events/frame_transform.py CLI RUVIS_CRATE` with Pillow.
Both Rust hosts read a translated source and a target during a real activation
callback, then apply the relative translation and width ratio to another box.
The fixture checks the committed frame callback value, intermediate bounds
and the final endpoints. Reduced motion uses an explicit transition override.

两种 Rust 宿主都从同步点击监听读取已变换的源盒和目标盒。测试按实际像素
检查 0、16、66、366 毫秒的指示线，另检查下一帧回调拿到的偏移与缩放值。
减少动效时样式显式取消过渡，四次取样均应位于终点。

### Client rectangle consistency / 客户区矩形一致性

Run `python -B tools/events/client_rect.py --browser CHROME` with Playwright.
Then run `python -B tools/events/matrix.py CLI RUVIS_CRATE --case ClientRect --case Scroll`.
ClientRect reads the same transformed element inside a click and from a timer,
before and after horizontal and vertical scrolling. The rectangle includes
the entire border box, even where the scrollport clips its paint.

Chrome 对照在 1、1.25、2 倍设备比例分别点击并滚动。宿主矩阵可用
`--scale` 指定比例。监听器与定时回调都应得到相同的逻辑坐标，滚动后
允许出现负数。裁剪仅影响可见区域，不缩小返回矩形。

### Anonymous event path / 匿名元素事件路径

Run `python -B tools/events/matrix.py CLI RUVIS_CRATE --case PathElement`.
The parent receives clicks from two anonymous buttons in reverse order. Rust
resolves each borrowed path entry with `target.as_element()` during synchronous
dispatch. A cloned target or a callback outside that dispatch cannot resolve an
element this way. JavaScript and TypeScript use `event.composedPath()` directly,
without importing the host module. Each handler stops at the delegation root
and reads the matched button’s descendant text.

两个按钮都没有 ID，按先 Two 后 One 的顺序点击。父级监听器从事件路径找到
按钮，读取其后代文字。Rust 在同步派发期间对借用的路径条目调用
`target.as_element()`。复制的条目或派发结束后的条目不能用来解析其他文档的元素。
脚本用例不导入宿主模块，以验证事件路径本身提供元素引用。

The same fixture checks that disabled and aria-disabled stay distinct.
Attribute reads preserve the difference between omitted tabindex, 0 and -1.
Use `--case ElementClick` to check direct JS and TS calls, including the
recursive click guard, canceled checkbox activation, return value and focus.
The Chrome control runs in `choice.py`.

同一夹具检查原生禁用、ARIA 禁用与 tabindex 的三种取值。另用
`--case ElementClick` 验证脚本主动点击。首轮取消后恢复未选中，第二次
点击依次通知 input 和 change。重复进入同一元素的 click 不再派发，
焦点仍在发起操作的按钮。Chrome 对照与脚本宿主均须得到 `PRPICT`。

### Form activation from a key listener / 按键监听器触发表单动作

Run `python -B tools/events/form.py --browser CHROME` and
`python -B tools/events/matrix.py CLI RUVIS_CRATE --case ActivationForm`.
The first click validates two empty inputs. The first invalid handler cancels
the default prompt. Focus moves to the second input. After both are filled,
the next click submits with submitter id send. The last two clicks check
canceling click and requesting reset. K marks the outer keyup listener.
The cumulative trace must be C, Ifirst, C, Ilast, K, C, Ssend, K, C, K, C, R, K.

Run `python -B tools/events/matrix.py CLI RUVIS_CRATE --case ScriptForm`
for JS and TS on both engines. Direct button clicks and a dispatched mouse
click reproduce the same sequence. K marks return to the caller. A second
form checks that an uncanceled reset restores the input without updating
the bound model or delivering a second reset event.

Run `python -B tools/events/matrix.py CLI RUVIS_CRATE --case DocumentCapture`
to verify capture on the first press, cancellation by task key, component
emissions before the target handler, unmount and remount. The outside action
receives a click as its base MouseEvent interface. The resource_teardown
test also checks that rejecting a narrower handler preserves the old listener.

### Scoped slot listeners

Run `python -B tools/events/matrix.py CLI RUVIS_CRATE --case ScopedHost --case SlotForward --case ScopedOrder`.
The first case binds the outlet explicitly to a component with an optional
accessible label. It exercises both lexical scopes, delayed opening, Escape
and a second trigger without a spread. The second case checks forwarding
of named and default slots without parameters. Run both Rust hosts.

Compare ScopedOrder with `python -B tools/events/scoped_slot.py --browser <chrome>`.
Vue invokes the provided focus callback first when the spread precedes the
local listener (PA), and last when it follows the listener (AP). An unbound
third button has neither the outlet's accessible label nor its listener.

Compare platform propagation with
`python -B tools/events/platform_listener.py --browser <chrome> --global-phase`.
Run the same assertions using `matrix.py` with `--case GlobalPhase`. The
scenario checks Window and Document capture and bubbling, the event path,
cancellation, removal during dispatch, AbortSignal and a listener registered
during capture for the subsequent bubble phase. It also dispatches a bubbling
`load` event from the leaf. Document receives capture and bubble callbacks.
Window receives neither and never appears in the path. The companion
`target_browser.py` check covers both values of `bubbles`. Run
`field_types.py <tsc.js>` to check the same TypeScript fixture against
`ruvue/host`. Type-only imports are erased before host bindings are resolved.

Run `--case DialogOrigin --case DialogReverse --case BackdropFocus` with a
renderer advertising tab-origin and backdrop-focus. The first two cases
start with a modal between two controls and no previously focused element.
Escape leaves focus empty. Tab then reaches the following control and
Shift+Tab reaches the preceding one. The focus log detects transient focus.

Run `--case ComponentPath` and compare against
`python -B tools/events/component_path.py --browser <chrome>`. The child
registers Document capture, an element listener and Window bubbling. Its
template listener and the parent's bubble listener see the cancellation.
Each listener compares the event path with its own scope's document,
window and element references. The final button invokes the child's
`click()` inside a parent listener. The child must observe capture,
both target listeners and Window bubbling before the parent resumes.
Canceling the nested event must leave the outer current target, phase,
path and cancellation state unchanged. This test covers one Worker.

The same browser command covers `--case ChildChoice`. The parent clicks
an unnamed child checkbox twice, then the user activates it directly.
The child reads the new checked state with the old model in `input`.
By the time the authored `change` listener runs, both must agree.
The HTML baseline installs the model assignment explicitly. The Vue
baseline uses the native checkbox `v-model` directive.

`--case RemountPath` retains a child button across unmount and remount.
Its old wrapper is disconnected. Calling `click()` must not activate
the replacement, and `dispatchEvent()` must finish with an empty path
and the old target. A second button tests whether the retired component
can still cancel clicks on the document. The HTML and Vue probes in
`component_path.py` explicitly remove the document and standalone target
listeners at teardown. A child also shares a standalone target through
`CustomEvent.detail`. The parent observes cancellation while the child
is mounted (A), successful dispatch after teardown (R), and exactly one
invocation of a newly attached listener (N). A new listener removed via
AbortSignal must stay silent.
The host releases listeners owned by the disposed component scope.
The test does not require keeping native controls or their listeners
alive after unmount.

Use `--case DialogRole` with alert-dialog support to switch the role of a
labelled container twice without moving focus away from its button.

Compare `--case ScrollFocus` against `python -B tools/events/scroll_focus.py
--browser <chrome>`. This case requires scroll-navigation. Tab centers
a clipped control, manual scrolling leaves focus alone, and Shift+Tab
reveals the previous control. Read-only inspection returns logical layout
coordinates with null rendered bounds outside the scroll viewport.

## Global passive defaults

Run `platform_listener.py --browser <chrome> --passive-defaults` and
`matrix.py <cli> <renderer> --case PassiveDefaults`. The first four
synthetic dispatches cover wheel, mousewheel, touchstart and touchmove on
Document and Window. An ordinary element remains cancelable. Duplicate registration preserves the first passive setting,
and removal matches the callback and capture flag. The final two wheel inputs exercise the scroll default action. An element listener
keeps the browser wheel event cancelable. The first input scrolls to 28
and the explicit non-passive listener blocks the second input.

For Rust run `matrix.py <cli> <renderer> --case DocumentWheel` in the same
batch. The first wheel reaches a default passive document capture listener.
Replacing that task with an explicit non-passive bubble listener blocks the
second scroll. Removing the task lets the third wheel scroll. The element
listener records cancellation before document bubbling and after capture.

## Standalone EventTarget

Run `platform_listener.py --browser <chrome> --event-bus` against HTML
and Vue, then `matrix.py <cli> <renderer> --case EventBus`. The same
handlers dispatch a cancelable CustomEvent to two independent targets.
The checks cover identity, phase and path cleanup, abort during dispatch,
listener objects, late registration, once, passive, nested dispatch of
the same event, and cancellation retained across dispatches.

Two engine differences need separate attention. With an independent
EventTarget in Chrome 159, registering a bubble listener before a capture
listener gave bubble then capture. A listener added during capture first
ran on the next dispatch. On a detached div Chrome invoked capture first
and included the new listener during the same bubble phase. Ruvue uses
the [DOM dispatch algorithm](https://dom.spec.whatwg.org/#concept-event-dispatch)
with separate phase snapshots for both targets. Also, Chrome skipped the
next listener after redispatching the very same event stopped with
stopImmediatePropagation on a standalone target. The first four steps
use a fresh event for that notification. The next two explicitly test
both differences. The strict browser check retains both HTML and Vue
traces and fails on Chrome 159 with `BA/BL` versus `ABL/BLS`.
Run `cargo test --locked -p ruvue-runtime --test event_target standalone_target`
to check the same phase order and redispatch on a parentless Rust target.

The final pair of steps checks stopPropagation on a target without a parent.
A capture listener A calls stopPropagation once. The other capture listener
B still runs, but the non-capturing listener C is skipped for that dispatch.
Dispatching the same event again must run B and C. Both adapters expect
`AB/BC`. Chrome 159 on standalone EventTarget reported `ABC/BC` in HTML
and Vue. Keep this discrepancy in the strict report. A detached element
with a parent followed the separate phase rules in the browser probe.
See [DOM invoke](https://dom.spec.whatwg.org/#concept-event-listener-invoke)
and [dispatch cleanup](https://dom.spec.whatwg.org/#concept-event-dispatch).

Run `platform_listener.py --browser <chrome> --listener-errors` and
`matrix.py <cli> <renderer> --case ListenerErrors` for synchronous
exceptions on an independent target and an element. In each case a
passive once listener throws (F), a second listener runs (T) and cancels
the event (C), the error is read once (E), and a new dispatch succeeds
(R). The browser harness observes the expected window error and leaves
unrelated exceptions visible. This check does not cover rejected promises.

### Viewport and reference-box translation

Run `python tools/events/matrix.py <cli> <ruvis-path> --case ViewportMotion`.
The 800 × 400 fixture samples a 100 × 40 button at 0, 100 and 200 ms.
It resolves percentages against the element, viewport units against the
window, and the negative initial distance through a CSS variable in
`calc()`. The final sample checks restoration of the underlying style
and a single 200 ms animation end. It does not test resizing during playback.


### Opting out of modal focus restoration

Run `--case DialogRestore` with a renderer supporting `modal-restore-focus=1`
and `tab-origin=1`. The trigger and viewport modal have separate wrappers.
Both Escape and a close action must leave focus empty. The trigger's focus
log catches even temporary restoration. Tab resumes at After, Shift+Tab
returns to Open, and a second modal without the attribute restores After.
Run DialogOrigin, DialogReverse and BackdropFocus alongside it.

## Focus and hover during CSS translation

Run `python tools/events/matrix.py <cli> <ruvis-path> --case MotionFocus --case MotionReverse --case MotionHover --case MotionHeld --case MotionBoth`
with a renderer that supports transformed navigation, tab origins and retained hover.
The browser probes are `motion_focus.py` and `motion_hover.py`.

MotionFocus checks that a focused child keeps focus when translated outside
the viewport. Removing its subtree clears focus without visiting the preceding
button. The next Tab continues at the logical gap left by the removed subtree.
MotionReverse verifies Shift+Tab returns to the preceding button exactly once.
MotionHover checks hover styling and pointer entry when a translation ends.
MotionHeld and MotionBoth repeat the same input with forwards and both fill
modes. A stationary pointer enters the held surface on the next mouse move,
even when its coordinates have not changed. A static replacement is hit
immediately.

## Accessibility announcements and resize observations

Run `python tools/events/matrix.py <cli> <ruvis-path> --case Announce` to verify
the Rust host reads mounted text, accepts one polite announcement and keeps
the group's name associated with its heading. The observer uses the border
box and reports 200 then 260 logical pixels. The ticket verifies delivery
to the renderer. It cannot confirm that a screen reader spoke the message.
Multiple submissions within a frame may replace one another.

## Inline text, resizing and isolated runs

Run `python tools/events/reflow.py` for the browser reference. Use the native
event matrix with `--case Reflow --case InlineName --case InlineDom` to check
border-box observation, overflow, accessible references and document queries.
InlineDom exercises Rust listener reads while the title ID and text change.
The title and following text share a paragraph. The inline spans do not
acquire independent physical layout boxes.

Run `python tools/events/test_matrix.py <cli> <ruvis-path>` from the repo root.
It compares single runs with a four-case matrix, checks report fields and PNG
bytes, and verifies that a failed middle case does not prevent the last case
from running. The matrix command must still fail overall.


### Path boundaries during removal and load / 卸载和加载时的路径边界

Run `python -B tools/events/detached_path.py --browser <chrome>` and
`python -B tools/events/matrix.py CLI RUVIS_CRATE --case DetachedPath`.
Removing the animated subtree at 50 ms must produce `Log101!`. The digits
are the path indices for parent capture, target, and parent bubble. Any
event escaping to the still-mounted outer element fails the scenario.
The Rust fixture reads EventPath. JS and TS read composedPath() and compare
the current target by identity. Keep the original AnimationRemove case.

动画运行 50 毫秒时移除整棵子树。父级捕获、目标与父级冒泡各一次，
路径只包含被移除的两个元素，外层不能收到事件。

Use `target_browser.py`, `platform_listener.py --global-phase` and the
`GlobalPhase` matrix to compare the lower-case load boundary against Load.
The CLI exposes the Rust rule as `eventContract.documentOnlyEvent`.
在 Document 上派发可冒泡的 load 和 Load，只有后者到达 Window。

### Rust keywords in component bindings

Run `python -B tools/events/matrix.py CLI RUVIS_CRATE --case RawParent`.
The Rust field component declares `r#type` and `r#move`. All parents pass
`type="Title"` and bind `v-model:move`. Two successive edits must update
the parent draft. The Rust parent runs in both native modes without a VM.
The JS and TS parents each use QuickJS and V8 with the same Rust child.
These mixed hosts report `rust-view` with `requiresVm=true`.

To measure pointer press and release target resolution, run
`cargo run --locked --release -p ruvue-runtime --example event_cost -- --common-target`.
Each row reports nanoseconds per query for the same node, siblings, or
release on the root. Depth counts the shared parent from the root at 1.

### List focus and active descendants

Run `python -B tools/events/matrix.py CLI RUVIS_CRATE --case ListRoles --case ActiveOption`
with a renderer exposing `list-box=1`, `accessible-disabled=1` and `active-descendant=1`.
Both cases run in rust-view and static Rust without a VM.

* ListRoles keeps one ul and li mounted. Tab skips the plain item, reaches
  the indexed option even while aria-disabled is true, and skips it again
  after reset. Five tree reads must report null, null, false, true, null for
  both ariaMultiselectable on the list and selected on the item.
* ActiveOption resolves an ID across a labelled group before the owner
  takes focus. Enter reads the owner and item through the live event.
  Changing ListBox to Menu and back yields selected, checked, selected.
  Only the applicable attribute is present at each step. The owner remains
  the sole Tab stop inside the composite.

### Tree event routing and native activation

Run these cases against a renderer advertising `tree=1`.

```text
python tools/events/matrix.py CLI RUVIS --case TreeClick --case TreeStates --case FlatRead --case OptionalPosition --case SelectorTree --case AnonymousRadio --case RadioOrder --case RadioOrderRtl
```

* TreeClick checks a Space handler that requests a click on a child checkbox.
  The first click is canceled. The second commits input and change before
  keydown reaches the next ancestor. Both preserve focus on the tree item.
  A physical press on the same checkbox transfers focus on pointerdown.
  A repeated programmatic click from its own click handler is suppressed.
* TreeStates distinguishes absent, false and true. A child group does not
  contribute to its parent item's accessible name. FlatRead and
  OptionalPosition read updated attributes in the key listener. SelectorTree
  keeps an unrelated button selector from treating an optional expanded
  state as a boolean class binding.
* AnonymousRadio compares arrow navigation with independent checked states
  and Tab stops. RadioOrder and RadioOrderRtl cover named groups.

### Nested activation and focus order

`WebElement::click()` returns `()`. In a live Rust listener, the compiler
can release the component borrow at a recognized click and resume the
method after the nested activation. HelperClick and TaskHelper read the
component state immediately after the call. They check rollback on the
first activation and committed state on the second. For a call the compiler
cannot split, use `tasks.click` with a continuation to read the result.
A queued request can still be pending when the next statement executes.

Run from the repository root. Keep the same output directory for the
browser capture, both native modes and the snapshot comparison.

```text
python -B tools/events/trace_checks.py
python -B tools/events/target_browser.py --browser CHROME
python -B tools/events/focus_order_browser.py --browser CHROME
python -B tools/events/matrix.py CLI RUVIS --case DirectClick --case CurrentClick --case LookupClick --case HelperClick --case TaskHelper --case HandleClick --case BranchClick --case MatchClick --case LoopClick --case EmitClick --case EmitClickProps --case ContextClick --case FocusOrder
python -B tools/events/activation_parity.py
```

LookupClick exercises a projected element, an inline lookup of a disabled button
and a shared reference to an indexed query result. Its cancellation, form
events, final state and focus must match DirectClick.

The activation comparison requires both native modes and checks the
ordered log and checkbox in each snapshot. FocusOrder separately checks
the release target and the active element during bubbling. Delete and
Backspace move focus during keydown. Enter moves it during the press
activation. Space releases on the original button before activation.
Calling focus twice on the same element must produce only one transfer.

## Listener path projection

Run `node tools/events/path_cache.mjs` from the workspace root. It loads the
compiler's event and listener adapters, counts full path decodes across two
document scopes and verifies that each callback sees its own current target.
The test also covers detached paths, escaped IDs, multi-digit indexes, a
mutated composedPath() copy and cleanup after the callback. Use the matrix
cases AdapterBridge, AdapterEvent and ComponentPath to check actual hosts.
The Router benchmark measures Rust projection, excluding JS decoding.

## Reviewed desktop differences

Keep the unfiltered scores and the input hashes. To list only new or changed
differences from a complete run, execute this command from the repository root.

    python -B tools/events/regression_delta.py tools/events/retained/desktop-943.json RESULTS

The archive records 41 scenarios and 50 strict observations. The three reasons
are the UI Events cancellation flags, desktop Escape versus injected IME edges,
and stopping repeat on release. Each entry identifies a group, a case, a SHA-256
of its scenario bytes and a multiset of SHA-256 digests over the entire comparison
row (including actual and expected values). A duplicate, a changed input, or
a changed comparison cannot use the previous exemption. A resolved difference
does not fail. Preserve the archive until a separate review approves an update.

The Web gate also accepts `--event-results RESULTS`. Include the verified
`proof.json` with the ledger SHA-256, renderer pin and resolved packages
per host. For each Ruvis path package, resolve its manifest under the
verified snapshot and record the inventory digest (`sha256:…`) as its
source in `packages`. A null lockfile source cannot establish that identity.
The renderer must match the current revision in tools/ci-baseline.json.
The archive's renderer identifies the historical evidence only. Mixed or
missing renderer sources and unlisted reports fail.
RESULTS contains counts.json keyed by row ID. Each row provides group, case,
input and strict (the raw issue count). Each GROUP-report.json contains cases
keyed by case ID and an issues array whose rows start with the case ID. Run the
normal capture, source identity and completeness checks first. This comparison
does not replace any strict platform or behavior checks. Missing evidence fails.

## Listener delivery

    python -B tools/events/delivery.py target/debug/ruvue.exe TYPESCRIPT_PACKAGE

Use the same TypeScript package directory as the event name inventory.
The desktop Web gate runs the extended check alongside the E12 behavior matrix.
The default run produces ten traces in `target/event-delivery` and indexes
them by event name in `delivery.json`. Pass `--out PATH` to keep runs separate.
Use `--extended` to include static Rust and independently compiled script hosts.
The extended run covers 16 traces and 504 steps. The host callback fixture uses
a native child with a script parent in each VM, so it has no shared-only variant.

To audit a saved run, repeat its command with `--verify-only`. Keep the original
output directory, CLI, TypeScript installation and host cache. The audit reads CLI
capabilities, recomputes the event inventory, checks the fixtures, and compares
the trace, executable and lockfile hashes with the saved receipt. It fails on
missing or changed evidence without launching a host or replacing files.

* The action fixture registers capturing listeners from the CLI contract intersected
  with HTMLElementEventMap. Its 48 steps cover pointer and touch input, selection,
  scrolling, drag, editing, clipboard, IME, forms, overlays, resource loading,
  motion, resize and a denied fullscreen request. The view reports each actual
  event type once. All engines must see the same first-occurrence order.
* The four-step host fixture uses [DeliveryDriver.rv](DeliveryDriver.rv) as a Rust
  child. A transport cancels a live image request and the host receives window
  snapshots for entry, repeated entry and exit. The parent must observe one
  `abort`, two `fullscreenchange` events and no load, error or fullscreenerror.
  The image worker may complete on either side of a window notification.
* Both fixtures run with Rust and with JS and TS on QuickJS and V8. The host
  fixture uses a mixed Rust view for each script engine. Neither fixture calls
  `dispatchEvent`. Host callbacks are controlled inputs, so these tests do not
  establish operating-system window behavior or hardware input fidelity.

The check rejects missing names, failed or out-of-order steps, wrong engines,
unexpected diagnostics and renderer lock drift. Keep raw DOM map gaps and
behavior discrepancies separate from listener reachability.

## Event name inventory

    node tools/events/name_coverage.cjs TYPESCRIPT_PACKAGE CAPABILITIES_JSON

Use the TypeScript package directory and the output of the tested CLI's
`capabilities --json`. The compiler resolves inherited event names in each
DOM map. Counts are independent per map. Event names, listener dispatch,
type checks and platform behavior are separate measurements.

    node tools/events/name_coverage.cjs TYPESCRIPT_PACKAGE CAPABILITIES_JSON --check-policy

The optional check compares missing HTMLElementEventMap names with the
[decision list](html-event-policy.json). It leaves the raw counts and absent
names intact. The report groups pending host capabilities under `deferred`
and obsolete or vendor-specific events under `excluded`. New gaps appear in
`unclassified` and fail the check. Newly implemented names and names removed
from lib.dom are listed separately for review. Duplicate decisions fail.
See the [rationale](../../docs/events-standard.zh-CN.md#htmlelementeventmap-未实现项).
