# Event integration checks

Run from the Ruvue workspace with the candidate Ruvis checkout. Verified with
`3541092d1b3f2c6be0346c245751bec390e4855f`. The registry release 0.2.3 lacks
raw-input, activation-preview, edit-preview and motion-events revision 1.

```powershell
cargo build --locked -p ruvue-cli
python tools/events/joint.py ../Ruvis --offline
python tools/events/matrix.py target/debug/ruvue.exe ../Ruvis
python tools/events/matrix.py target/debug/ruvue.exe ../Ruvis --case Boundary --scale 1.25
python tools/events/matrix.py target/debug/ruvue.exe ../Ruvis --case Boundary --scale 2
npm install --prefix target/m21/vue --ignore-scripts --no-audit --no-fund vue@3.5.22
python tools/events/auxiliary.py --browser "C:/Program Files/Google/Chrome/Application/chrome.exe"
python tools/events/boundary.py --browser "C:/Program Files/Google/Chrome/Application/chrome.exe"
```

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
python tools/events/joint.py ../Ruvis/target/clip --offline --clipboard
python tools/events/matrix.py target/debug/ruvue.exe ../Ruvis/target/clip --case Clipboard
```

All checks use an in-memory adapter or an adapter that refuses reads and writes.
The synchronous Rust listener can read paste text and stage plain text for copy
or cut. A staged write takes effect only when default processing is canceled.
The template checks cover notification, once, and cancellation. Queued script
methods do not receive system clipboard access or an editable DataTransfer.

## Primary activation

Run `python tools/events/activation.py --browser "C:/Program Files/Google/Chrome/Application/chrome.exe"`
and `python tools/events/matrix.py target/debug/ruvue.exe ../Ruvis/target/sel --case Activation`.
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
$env:RUVIS_PATH = (Resolve-Path ../Ruvis/target/parent).Path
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
python tools/events/joint.py ../Ruvis/target/parent --clipboard --selection --offline
python tools/events/matrix.py target/debug/ruvue.exe ../Ruvis/target/parent --case Toggle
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
python tools/events/matrix.py target/debug/ruvue.exe ../Ruvis/target/clip --case Selection
python tools/events/matrix.py target/debug/ruvue.exe ../Ruvis/target/sel --case SelectionDrag
python tools/events/joint.py ../Ruvis/target/sel --clipboard --selection --offline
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

Run `python tools/events/matrix.py <cli> <ruvis> --case Choice --case Prevent --case Toggle`
with a Ruvis checkout that supports activation-preview. Choice and Prevent
register both `@click` and `@click.prevent.once`. The first activation invokes
both listeners and leaves the checkbox model or disclosure state unchanged.
The next two activations each invoke the ordinary listener and toggle the
control once. Toggle checks the independent state notifications. Run `python tools/events/choice.py --browser <chrome>` for the HTML and Vue
reference traces. Choice reads the provisional checked value during click.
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
Generated worker callbacks receive snapshots. Changes to a snapshot cannot
alter another listener's view or a pending submission. There is no file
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
value and a select. [Rust](EditorParent.rv) reads EventSnapshot and the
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
python tools/events/matrix.py <cli> <ruvis> --case ResetSelect --case SelectEvent --case SelectCapture --case SelectParent --case SelectValidity
```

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

Use Ruvis candidate 67bb1e0 with drag-events revision 1 for the combined run.

```powershell
python tools/events/capture.py --browser $browser
python tools/events/transfer.py --browser $browser
python tools/events/autodrag.py --browser $browser
python tools/events/joint.py ../Ruvis/target/drag --drag --selection --clipboard
python tools/events/matrix.py $cli ../Ruvis/target/drag --case Capture --case Transfer --scale 1.25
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
python tools/events/joint.py ../Ruvis/target/effects --drag --effects --selection --clipboard
python tools/events/joint.py ../Ruvis/target/empty --drag --effects --empty --selection --clipboard
python tools/events/matrix.py $cli ../Ruvis/target/effects --case AutoDrag --case Data --case Transfer --scale 1.25
```

Ruvis d72a5d1 exposes drag-effects revision 1. The effects harness passes the
same offer between two independent scenes. Ctrl proposes copy, Ctrl+Shift
cannot request an excluded link and Shift proposes move. Only the final drop
can read the two payloads. This exercises the scene API independently of
the desktop window loop. The earlier 67bb1e0 transport can negotiate within
one InputTree. A boolean cross-window confirmation cannot identify a move.

Run `python tools/events/joint.py ../Ruvis/target/dragmods --drag --effects --empty --source-modifiers --selection --clipboard`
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
Queued methods read snapshots. Inline literal setters and synchronous Rust
listeners can mutate an active drag. Use the typed Rust API for computed
values. No OS drag protocol or file deletion is performed by these tests.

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

### Composed flag

Run `python tools/events/composed.py --browser <chrome>` after generating the reference with `tools/docs.py`. The probe captures browser-generated events and compares each observed value against the CLI registry. Chrome 159.0.8154.108 reported 64 distinct kinds, with 63 matching. The strict probe exits nonzero for `submit`. Chrome set `composed` to true. The [HTML submission algorithm](https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#form-submission-algorithm) initializes bubbles and cancelable, leaving composed at the [DOM default](https://dom.spec.whatwg.org/#dictdef-eventinit) of false. Keep the discrepancy visible. The run did not observe abort, copy, cut or paste. The probe does not change the system clipboard. Raw observations are in `target/event-matrix/composed.json`.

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
Snapshot replays common.json with [Snapshot.rv](Snapshot.rv) for native Rust and CommonTS/CommonJS for the script engines. The Rust fixture uses a dynamic method reference, an explicit $event argument and a snapshot between two scalar parameters. It checks phase, timestamp, path, target identifiers and the change in defaultPrevented during propagation. EventSnapshot is an owned observation made at listener invocation. It contains no live scene handle. Only the synchronous router can cancel the default action.
SnapshotChoice compares two checkbox activations with Vue. The Rust checkbox handler receives the snapshot plus a scalar checked value. Both ancestor listeners receive only their declared snapshot. JS and TS observe the checkbox through event.target in all three phases.
Implicit presses Enter in a single-field form without a submit button. The Rust listener checks the snapshot and an empty submitter ID. Script listeners check submitter === null and defaultPrevented.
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
Methods mixing controls with application state, asynchronous work or arbitrary expressions do not have synchronous cancellation support. Keep the decision in a modifier or a separate control-only listener. Worker snapshots carry no dispatch authority.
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
python tools/events/pointermods.py --browser <chrome>
```

PointerMods changes held keys between press, motion and release. The browser
probe checks the seven physical mouse events in HTML and Vue. The final named
button activations exercise the scenario API only. Explicit modifier fields on
a named click override the held state for that action.

Contact starts two touches, prevents the first default press, cancels the second
and reuses the first identifier for a pen tap. ContactCapture moves outside the
button and checks implicit capture. Each G marks capture, M motion, X cancellation,
U release, L loss of capture and C button activation. The expected sequence
GMGXLUL includes two distinct capture lifetimes. The pen then produces GULC.
These checks inject samples into the host. They do not establish hardware pen
support or browser parity for compatibility clicks following canceled touch input.
