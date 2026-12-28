"""Cross-check keyEdge location expectations with trusted browser events."""
import argparse
import json
from pathlib import Path

from boundary import OUT, sync_playwright


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    steps = json.loads((Path(__file__).parents[1] / "m35/keyboard.json").read_bytes())["steps"]
    expected = []
    for index, step in enumerate(steps):
        edge = step.get("keyEdge")
        if not edge or edge.get("code") not in {"ShiftLeft", "ControlRight", "NumpadEnter", "ArrowLeft"}:
            continue
        pressed = edge["pressed"]
        label, location = steps[index + 1]["assertVisible"].split()
        if label != ("Down" if pressed else "Up"):
            raise ValueError(step)
        expected.append(["keydown" if pressed else "keyup", edge["key"], edge["code"], int(location), 1, True])

    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        page = browser.new_page(offline=True)
        page.set_content("<button>Next</button>")
        page.locator("button").focus()
        page.evaluate("""() => {
            window.records = []
            for (const type of ["keydown", "keyup"]) {
                window.addEventListener(type, e => {
                    records.push([type, e.key, e.code, e.location, e.eventPhase, e.isTrusted])
                    e.preventDefault()
                }, true)
            }
        }""")
        for code in ("ShiftLeft", "ControlRight", "NumpadEnter", "ArrowLeft"):
            page.keyboard.press(code)
        records = page.evaluate("records")
        OUT.mkdir(parents=True, exist_ok=True)
        (OUT / "key-location.json").write_text(
            json.dumps({"browser": browser.version, "records": records}), encoding="utf8")
        if len(expected) != 8 or records != expected:
            raise RuntimeError((records, expected))
        print(browser.version, len(records), "trusted key edges matched")
        browser.close()


if __name__ == "__main__":
    main()
