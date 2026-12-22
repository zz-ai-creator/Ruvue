"""Compare the ClientRect fixture with Chromium using a real click and wheel."""
import argparse
import json
from pathlib import Path

from boundary import OUT, sync_playwright

HERE = Path(__file__).parent
parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
source = (HERE / "ClientRect.rv").read_text(encoding="utf8")
style = source.split("<style>")[1].split("</style>")[0]
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    results = {}
    for scale in (1, 1.25, 2):
        page = browser.new_page(viewport={"width": 400, "height": 260},
                                device_scale_factor=scale)
        page.set_content("<!doctype html><style>body{margin:0}" + style +
                         '</style><div class="panel"><div id="surface"></div></div>'
                         '<button>Measure</button>')
        page.evaluate("""() => {
            window.log = [];
            const sample = () => {
                const r = document.getElementById("surface").getBoundingClientRect();
                log.push([r.x, r.y, r.width, r.height]);
            };
            document.querySelector("button").onclick = () => {
                sample();
                setTimeout(sample, 10);
            };
        }""")
        page.locator("button").click()
        page.wait_for_function("log.length === 2")
        page.mouse.move(20, 30)
        page.mouse.wheel(40, 60)
        page.wait_for_function("""() => {
            const panel = document.querySelector(".panel");
            return panel.scrollLeft === 40 && panel.scrollTop === 60;
        }""", timeout=3000)
        page.locator("button").click()
        page.wait_for_function("log.length === 4")
        results[str(scale)] = page.evaluate("log")
        assert results[str(scale)] == [[20, 0, 400, 280]] * 2 + [[-20, -60, 400, 280]] * 2
        page.close()
    OUT.mkdir(exist_ok=True, parents=True)
    report = json.dumps(dict(browser=browser.version, samples=results))
    (OUT / "client-rect.json").write_text(report, encoding="utf8")
    print(report)
    browser.close()
