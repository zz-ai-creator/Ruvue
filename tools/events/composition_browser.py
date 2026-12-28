"""Check keyboard composition flags and text commit with real Chromium input."""
import argparse
import json
from pathlib import Path
from playwright.sync_api import sync_playwright


def observe(browser, cancel):
    page = browser.new_page()
    page.context.set_offline(True)
    page.set_content('<input aria-label="Memo">')
    page.evaluate("""cancel => {
        window.trace = [];
        for (const type of ["compositionstart","compositionend","keydown","keyup"]) {
            document.addEventListener(type, e => {
                if (cancel && e.isComposing) e.preventDefault();
                trace.push([e.type, e.key, e.isComposing, e.defaultPrevented]);
            });
        }
    }""", cancel)
    page.focus("input")
    cdp = page.context.new_cdp_session(page)
    page.keyboard.press("ArrowLeft")
    cdp.send("Input.imeSetComposition", {"text": "ni", "selectionStart": 2, "selectionEnd": 2})
    page.keyboard.press("ArrowRight")
    cdp.send("Input.insertText", {"text": "你"})
    page.keyboard.press("ArrowLeft")
    data = page.evaluate("""() => ({trace, value:document.querySelector("input").value,
        focused: document.activeElement === document.querySelector("input")})""")
    page.close()
    return data


def main():
    if not __debug__:
        raise RuntimeError("Assertions required")
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser")
    args = parser.parse_args()
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        try:
            results = [observe(browser, cancel) for cancel in (False, True)]
            out = Path(__file__).resolve().parents[2] / "target/event-matrix"
            out.mkdir(exist_ok=True, parents=True)
            path = out / f"composition-{browser.version}.json"
            path.write_text(json.dumps(results, ensure_ascii=False, indent=2), encoding="utf8")
            print(browser.version, path)
        finally:
            browser.close()
    for cancel, data in enumerate(results):
        assert data["value"] == "你" and data["focused"], data
        assert data["trace"] == [
            ["keydown", "ArrowLeft", False, False], ["keyup", "ArrowLeft", False, False],
            ["compositionstart", None, None, False],
            ["keydown", "ArrowRight", True, bool(cancel)], ["keyup", "ArrowRight", True, bool(cancel)],
            ["compositionend", None, None, False],
            ["keydown", "ArrowLeft", False, False], ["keyup", "ArrowLeft", False, False],
        ], data


if __name__ == "__main__":
    main()
