"""Record the single-line keyboard baseline for SingleArrows."""
import argparse
import json
from pathlib import Path

from playwright.sync_api import sync_playwright


def sample(page, readonly, start, end, action):
    page.locator("input").evaluate(
        "(el, range) => { el.focus(); el.setSelectionRange(...range) }",
        [start, end],
    )
    page.keyboard.press(action)
    actual = page.locator("input").evaluate(
        "el => [el.selectionStart, el.selectionEnd, el.selectionDirection]"
    )
    return dict(readonly=readonly, initial=[start, end], action=action, result=actual)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser")
    args = parser.parse_args()
    rows = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(**(
            {"executable_path": args.browser} if args.browser else {"channel": "chrome"}
        ))
        version = browser.version
        page = browser.new_page()
        for readonly in (True, False):
            attr = "readonly" if readonly else ""
            page.set_content(f'<!doctype html><input value="ABCD" {attr}>')
            for start, end in [(0, 4), (2, 2), (1, 3)]:
                for key, edge in [("ArrowUp", "Home"), ("ArrowDown", "End")]:
                    for shift in ("", "Shift+"):
                        expected = "Home" if readonly and not shift else edge
                        for action in (shift + key, shift + expected):
                            rows.append(sample(page, readonly, start, end, action))
        browser.close()
    out = Path(__file__).resolve().parents[2] / "target/event-matrix/single-arrows.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(dict(version=version, rows=rows), indent=2), encoding="utf8")
    for arrow, edge in zip(rows[::2], rows[1::2]):
        if arrow["result"] != edge["result"]:
            raise AssertionError((arrow, edge))
    print(version, len(rows), out)


if __name__ == "__main__":
    main()
