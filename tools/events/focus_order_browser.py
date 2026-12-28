"""Record actual browser key edges and focus, including the same-key release target."""
import argparse
import json
from boundary import OUT, sync_playwright

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--browser", required=True)
args = parser.parse_args()
if not __debug__:
    raise RuntimeError("Enable assertions")
cases = {}
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page()
    for key, order in (("Delete", "OIDU"), ("Backspace", "OIDU"),
                       ("Enter", "DOICU"), ("Space", "DUOIC")):
        page.set_content('<div><button id="first">First</button><button id="next">Next</button></div>')
        page.evaluate("""() => {
            const first = document.querySelector('#first');
            const next = document.querySelector('#next');
            first.focus();
            window.rows = [];
            function transfer() { next.focus(); next.focus(); }
            first.addEventListener('keydown', event => {
                if (['Backspace','Delete'].includes(event.key)) transfer();
            });
            first.addEventListener('click', transfer);
            for (const [type, code] of Object.entries({
                focusout:'O', focusin:'I', keydown:'D', keyup:'U', click:'C'
            })) first.parentElement.addEventListener(type, e => {
                rows.push([code, e.target.id, document.activeElement.id,
                           e.relatedTarget?.id ?? '', e.defaultPrevented, e.isTrusted]);
            });
        }""")
        page.keyboard.press(key)
        rows = page.evaluate("rows")
        assert "".join(row[0] for row in rows) == order, rows
        for code, target, active, related, prevented, trusted in rows:
            assert trusted and not prevented, rows
            assert target == ("next" if code == "I" or code == "U" and key != "Space" else "first"), rows
            assert related == {"O": "next", "I": "first"}.get(code, ""), rows
            before = order.index(code) < order.index("O")
            assert active == ("" if code == "O" else "first" if before else "next"), rows
        cases[key] = rows
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "focus-order-browser.json").write_text(
        json.dumps({"browser": browser.version, "cases": cases}, indent=2), encoding="utf8")
    print(browser.version, sum(map(len, cases.values())), "events verified")
    browser.close()
