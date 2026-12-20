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
and each assertion. Boundary, Pointer and Edit run on static Rust, Rust view,
TS and JS on both QuickJS and V8 with shared and compiled hosts. Keys and
Animation exercise the two Rust hosts. Hint exercises slot projection on the
four TS hosts and retains the 249/250 ms timer boundary. It tracks the active
hint in a shared model. A focus or pointer listener never receives an extra
visibility flag.

These checks do not establish OS-level pointer capture, IME behavior in a real
window, or synchronous cancellation from arbitrary script callback bodies.
