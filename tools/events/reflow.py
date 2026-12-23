"""Compare border-box observations with the unwrapped scrolling width."""
import argparse
import json
from pathlib import Path

from boundary import OUT, sync_playwright


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    css = Path(__file__).with_name("Reflow.rv").read_text(encoding="utf8").split("<style>")[1].split("</style>")[0]
    cases = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        for scale in (1, 1.25, 2):
            page = browser.new_page(device_scale_factor=scale)
            page.set_content(f'<style>{css}</style><div id="box" class="sample"><div class="item"></div><div class="item"></div></div>')
            rows = page.evaluate("""async () => {
                let minimum = 0
                const rows = [], box = document.getElementById("box")
                const observer = new ResizeObserver(([entry]) => {
                    const width = entry.borderBoxSize[0].inlineSize
                    if (!box.classList.contains("stacked")) minimum = box.scrollWidth
                    box.classList.toggle("stacked", width < minimum)
                    rows.push([width, minimum, width < minimum])
                })
                observer.observe(box, {box: "border-box"})
                for (const wide of [false, true, false]) {
                    box.classList.toggle("wide", wide)
                    await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))
                }
                observer.disconnect()
                return rows
            }""")
            page.close()
            cases.append({"scale": scale, "rows": rows})
        OUT.mkdir(parents=True, exist_ok=True)
        (OUT / "reflow.json").write_text(json.dumps({"version": browser.version, "cases": cases}, indent=2))
        browser.close()
    for case in cases:
        assert case["rows"] == [[120, 168, True], [220, 168, False], [120, 168, True]], case
        print(case)


if __name__ == "__main__":
    main()
