# Fixed-height component rows

Opt in with `<div windowing="fixed" class="viewport">`. Omit the attribute or use `none` to mount all rows. [Editors.rv](Editors.rv) uses a keyed Rust component with its own editable state. Component instances survive scrolling. Only visible rows have native scene nodes.

Use one vertical, non-wrapping flex scroll container per view and one direct keyed repeat. Set positive fixed CSS heights on both container and row. Use non-growing, non-shrinking rows in normal flow. Keep vertical padding, borders, gaps and row margins out of the interval geometry. Put decoration inside the row. Dynamic heights, nested repeats and conditional filtering are outside this contract. Older hosts must be rebuilt to read the new binding flag.

Run `python tools/m38/fixed.py <cli>` from the repository root. It checks the row count with both configurations on one binary, as well as invalid values and unsupported geometry. On Windows, `python tools/m38/watch.py <cli>` uses a temporary copy to switch the interval on and off and checks the host process, binary timestamp and mounted nodes. Run `python tools/m38/window.py <cli> --memory` for the software RGB and memory comparison. The internal environment switch used by the comparison is unnecessary for applications.

On Windows at 125% DPI, run `python tools/m38/access.py software.json` with the software build report for Window.rv. The probe only reads buttons owned by the launched process. Two six-notch wheel messages and their reversals produce first indices 0, 9, 18, 9 and 0, with exactly ten distinct named buttons in order. This checks UI Automation exposure, not spoken output or offscreen virtual item navigation.
