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
The Rust router dispatches dblclick after the second click. The older template
dblclick and unmodified click paths still require migration. This test does
not cover the control's default action after canceled pointerdown.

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
