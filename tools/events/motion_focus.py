"""Check focus during a CSS transform, offscreen hold and DOM removal."""
import argparse
import json
from boundary import OUT, sync_playwright


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        cases = []
        for fill, key in [(f,k) for f in ("none", "forwards") for k in ("Tab", "Shift+Tab")]:
            page = browser.new_page(viewport={"width": 400, "height": 240})
            page.set_content("""<style>
                body { margin:0; overflow:hidden }
                section { width:140px; overflow:hidden }
                .exit { animation: exit 100ms linear """ + fill + """ }
                @keyframes exit { from { transform:translateX(0px) } to { transform:translateX(-140px) } }
            </style><button id="open">Open</button><section><button id="close">Close</button></section>
                <button id="after">After</button>""")
            page.evaluate("""() => {
                window.log = []
                for (const kind of ['focus','blur','animationend']) {
                    document.addEventListener(kind, e => log.push([kind,e.target.id,document.activeElement.id]),true)
                }
                document.querySelector('#close').onclick = () => document.querySelector('section').className = 'exit'
            }""")
            page.click("#close")
            page.wait_for_function("log.some(([type]) => type === 'animationend')")
            result = page.evaluate("""() => {
                const close = document.getElementById('close')
                const active = document.activeElement.id
                const right = close.getBoundingClientRect().right
                document.querySelector('section').remove()
                return {active,right,removed:document.activeElement.tagName,log}
            }""")
            page.keyboard.press(key)
            result["next"] = page.evaluate("document.activeElement.id")
            cases.append({"fill": fill, "key": key, **result})
            page.close()
        OUT.mkdir(parents=True, exist_ok=True)
        (OUT / "motion-focus.json").write_text(json.dumps({"version": browser.version, "cases": cases}, indent=2))
        browser.close()
    for case in cases:
        print(case)
        assert case["active"] == "close" and case["removed"] == "BODY"
        assert (case["right"] < 0) == (case["fill"] == "forwards")
        assert case["next"] == ("after" if case["key"] == "Tab" else "open")
        assert [at for kind, at, _ in case["log"] if kind == "focus"] == ["close"]


if __name__ == "__main__":
    main()
