"""Chrome reference for the synthetic_click_dispatch Rust tests."""
import argparse
import json

from boundary import OUT, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
OUT.mkdir(exist_ok=True, parents=True)
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page()
    page.set_content("<!doctype html><main></main>")
    cases = page.evaluate("""() => {
        const root = document.querySelector("main");
        const cases = [];
        for (const type of ["checkbox", "radio"]) {
            for (const ctor of [CustomEvent, MouseEvent, PointerEvent, WheelEvent, DragEvent]) {
                for (const disabled of [false, true]) {
                    const a = document.createElement("input"), b = document.createElement("input");
                    a.type = b.type = type;
                    a.name = b.name = "choices";
                    root.replaceChildren(a, b);
                    a.checked = true;
                    b.indeterminate = type === "checkbox";
                    b.disabled = disabled;
                    const state = () => [a.checked, b.checked, b.indeterminate];
                    const trace = [];
                    const observe = e => trace.push([e.type, ...state()]);
                    for (const key of ["click", "input", "change"])
                        root.addEventListener(key, observe, true);
                    b.addEventListener("click", e => e.preventDefault(), {once:true});
                    const run = () => {
                        const ok = b.dispatchEvent(new ctor("click", {bubbles:true,cancelable:true}));
                        return [ok, trace.splice(0), state()];
                    };
                    cases.push({type, ctor:ctor.name, disabled, runs:[run(),run(),run()]});
                    for (const key of ["click", "input", "change"])
                        root.removeEventListener(key, observe, true);
                }
            }
        }
        return cases;
    }""")
    (OUT / "choice-dispatch.json").write_text(json.dumps(
        {"version": browser.version, "cases": cases}, indent=2), encoding="utf8")
    for case in cases:
        radio = case["type"] == "radio"
        old = [True, False, not radio]
        active = case["ctor"] in ("MouseEvent", "PointerEvent")
        new = [not radio, True, False] if active else old
        final = [True, False, False] if active and not radio else new
        expected = []
        for i, (preview, result) in enumerate([(new, old), (new, new), (final, final)]):
            kinds = ["click"]
            if active and (i == 1 or (i == 2 and not radio)):
                kinds.extend(["input", "change"])
            expected.append([i != 0, [[k, *preview] for k in kinds], result])
        assert case["runs"] == expected, (case, expected)
    print(browser.version, len(cases), "cases", 3 * len(cases), "dispatches")
    browser.close()
