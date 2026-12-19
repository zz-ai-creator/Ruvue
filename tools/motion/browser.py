"""Sample CSS values for the shared timeline vectors in Chrome."""
import json
from pathlib import Path
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[2]
out = root / "target/motion-browser"
out.mkdir(exist_ok=True, parents=True)
css = (root / "examples/motion/App.rv").read_text().split("<style", 1)[1].split(">", 1)[1].split("</style>")[0]
cases = json.loads((root / "tools/motion/vectors.json").read_text())["cases"]
with sync_playwright() as pw:
    browser = pw.chromium.launch(channel="chrome")
    page = browser.new_page(viewport={"width":320,"height":240})
    page.set_content("<style>body{margin:0}" + css + "</style><main class=stage>" +
                     "".join(f'<div class="{k}"></div>' for k in ["rotor","pulse","fade","zoom","slide"]) +
                     "</main>")
    samples = page.evaluate("""async () => {
        const find = cls => document.querySelector("." + cls)
        const records = []
        const animations = document.getAnimations()
        const freeze = async a => { a.pause(); await a.ready }
        await Promise.all(animations.map(freeze))
        const values = (ms, a) => {
            a.currentTime = ms
            const s = getComputedStyle(a.effect.target)
            if (a instanceof CSSTransition) return parseFloat(s.translate)
            switch (a.animationName) {
                case "spin": return parseFloat(s.rotate)
                case "zoom": return [parseFloat(s.scale), +s.opacity]
                default: return +s.opacity
            }
        }
        const slide = find("slide")
        const toggle = async () => {
            slide.classList.toggle("on")
            const [a] = slide.getAnimations()
            if (!(a instanceof CSSTransition)) throw Error("No native transition")
            await freeze(a)
            return a
        }
        const forward = await toggle()
        records.push(["reverse",80,values(80,forward)])
        const back = await toggle()
        for (const ms of [120,160]) records.push(["reverse",ms,values(ms-80,back)])
        for (const [name, key, times] of [
            ["spin","rotate",[0,250,500,750,1000]],
            ["fade","opacity",[500]], ["pulse","pulse",[150,300,650]],
            ["zoom","scale-opacity",[100]]]) {
            const a = animations.find(x => x.animationName === name)
            for (const t of times) records.push([key,t,values(t,a)])
            if (name === "spin") {
                a.effect.updateTiming({iterations:1,fill:"both"})
                records.push(["finite",1000,values(1000,a)])
            }
        }
        return {samples:records, duration:back.effect.getTiming().duration}
    }""")
    browser.close()
(out / "samples.json").write_text(json.dumps(samples, indent=2))
actual = {(k,t):v for k,t,v in samples["samples"]}
assert samples["duration"] == 80, samples
assert [actual["rotate",t] for t in (0,250,500,750,1000)] == [0,90,180,270,0]
for case in cases:
    for ns, value in case["samples"]:
        key = case["name"]
        if key == "rotate" and ns == case["duration"]:
            key = "finite"
        assert actual[key, ns//1_000_000] == value, (key, ns, value, actual)
print(len(cases), "Chrome vectors passed")
