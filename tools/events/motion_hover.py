"""Compare stationary pointer hit changes with an actual Vue replacement in Chrome."""
import argparse
import json
from itertools import product
from pathlib import Path
from boundary import OUT, VUE, sync_playwright


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    src = Path(__file__).with_name("MotionHover.browser.html").read_text(encoding="utf8")
    script = src.split('<script>')[1].split("</script>")[0]
    template = src.split("<template>")[1].split("</template>")[0]
    template = template.replace("<window ", "<div ").replace("</window>", "</div>")
    css = src.split("<style>")[1].split("</style>")[0]
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        results = []
        for scale, fill in product((1, 2), ("none", "forwards", "both")):
            page = browser.new_page(viewport={"width": 400, "height": 240}, device_scale_factor=scale)
            page.set_content('<main id="app"></main>')
            page.add_script_tag(path=str(VUE))
            page.add_style_tag(content=css + ".moving { animation-fill-mode: " + fill + "; }")
            page.evaluate("""template => {
                const {ref} = Vue
                window.log = []
                for (const type of ['pointerover','animationend']) {
                    document.addEventListener(type, e => log.push([type, e.target.tagName, e.target.textContent]))
                }
                Vue.createApp({template, setup() {
            """ + script + """
                    return {step, next, finish, seen, over}
                }}).mount('#app')
            }""", template)
            states = []

            def sample():
                page.evaluate("() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(() => r())))")
                page.evaluate("log.push(['sample'])")
                states.append(page.evaluate("""() => {
                    const el = document.elementFromPoint(60,35)
                    return [el.textContent, getComputedStyle(el).backgroundColor]
                }"""))

            page.mouse.move(60, 35)
            sample()
            page.mouse.down()
            page.mouse.up()
            page.wait_for_function("log.some(([t]) => t==='animationend')")
            sample()
            page.mouse.move(60, 35)
            sample()
            page.mouse.down()
            page.mouse.up()
            sample()
            results.append({"scale": scale, "fill": fill, "states": states, "events": page.evaluate("log")})
            page.close()
        OUT.mkdir(parents=True, exist_ok=True)
        (OUT / "motion-hover.json").write_text(json.dumps({"version": browser.version, "results": results}, indent=2))
        browser.close()
    for row in results:
        hovered = "rgb(18, 52, 86)"
        plain = "rgb(255, 255, 255)"
        restored = row["fill"] == "none"
        assert row["states"] == [
            ["Open", hovered], ["Moving", hovered if restored else plain],
            ["Moving", hovered], ["Static", hovered]
        ], row
        timing = [0, 0, 0, 0, 0]
        index = 0
        for e in row["events"]:
            if e == ["sample"]:
                index += 1
            elif e == ["pointerover", "BUTTON", "Moving"]:
                timing[index] += 1
        assert timing == ([0, 1, 0, 0, 0] if restored else [0, 0, 1, 0, 0]), row
        print(row["scale"], row["fill"], row["states"])


if __name__ == "__main__":
    main()
