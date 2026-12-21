"""Compare real Chromium input with Vue 3 and the Ruvue boundary scenario."""
import argparse
import json
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "target/event-matrix"
VUE = ROOT / "target/m21/vue/node_modules/vue/dist/vue.global.prod.js"
LISTENERS = {
    "parent": {"pointerenter": "P", "pointerleave": "Q", "focusin": "I", "focusout": "O"},
    "inside": {"pointerenter": "C", "pointerleave": "L", "focus": "F", "blur": "B"},
}
HTML = """<!doctype html><style>
body{margin:0} #parent{width:200px;height:100px} #inside{width:80px;height:40px}
</style><main id="app"><div id="parent"><button id="inside">Inside</button></div>
<button id="after">After</button></main>"""


RELATED = {
    "one": {"pointerover": "P", "mouseout": "M", "focus": "F", "blur": "B"},
    "two": {"pointerover": "P", "focus": "F", "blur": "A"},
}
RELATED_HTML = """<!doctype html><style>
body{margin:0} button{display:block;width:120px;height:40px}
</style><main id="app"><button id="one">One</button><button id="two">Two</button>
<button>Three</button></main>"""


def record(browser, scale, vue, related=False):
    page = browser.new_page(viewport={"width": 320, "height": 220}, device_scale_factor=scale)
    page.set_content(RELATED_HTML if related else HTML)
    page.evaluate("""() => {
        window.trace=[];
        window.mark=(symbol,e)=>trace.push({symbol,type:e.type,phase:e.eventPhase,
            target:e.target.id,listener:e.currentTarget.id,related:e.relatedTarget?.id,
            bubbles:e.bubbles,cancelable:e.cancelable,trusted:e.isTrusted,
            clientX:e.clientX,clientY:e.clientY});
    }""")
    if vue:
        page.add_script_tag(path=str(VUE))
        assert page.evaluate("Vue.version") == "3.5.22"
    page.evaluate("""([listeners,vue])=>{
        for (const [id,map] of Object.entries(listeners)) {
            const node=document.getElementById(id);
            for (const [type,symbol] of Object.entries(map)) {
                if(vue) node.setAttribute('v-on:'+type,"mark('"+symbol+"',$event)");
                else node.addEventListener(type,e=>mark(symbol,e));
            }
        }
        if(vue) Vue.createApp({methods:{mark:window.mark}}).mount('#app');
    }""", [RELATED if related else LISTENERS, vue])
    if related:
        page.mouse.move(20, 20)
        page.mouse.move(20, 60)
        for button in page.locator("button").all():
            button.focus()
    else:
        for x, y in [(20, 20), (140, 60), (280, 180)]:
            page.mouse.move(x, y)
        page.keyboard.press("Tab")
        page.keyboard.press("Tab")
    result = page.evaluate("window.trace")
    page.close()
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True)
    steps = json.loads(Path(__file__).with_name("boundary.json").read_bytes())
    expected = steps[-1]["assertVisible"].split()[-1]
    with sync_playwright() as driver:
        browser = driver.chromium.launch(executable_path=args.browser)
        for scale in (1, 1.25, 2):
            html, vue = [record(browser, scale, mode) for mode in (False, True)]
            data = {"browser": browser.version, "scale": scale, "html": html, "vue": vue}
            (OUT / f"chrome-boundary-{scale}.json").write_text(json.dumps(data, indent=2), encoding="utf8")
            if html != vue or not all(e["trusted"] for e in html):
                raise RuntimeError(data)
            order = "".join(e["symbol"] for e in html)
            if order != expected:
                raise RuntimeError((order, expected))
            left, right = [record(browser, scale, mode, True) for mode in (False, True)]
            sequence = "".join(e["symbol"] + (e.get("related") or "") for e in left)
            steps = json.loads(Path(__file__).with_name("related.json").read_bytes())
            if (left != right or [e.get("related") for e in left] !=
                    [None, "one", "two", None, "two", "one", ""] or
                    "Order " + sequence != steps[-1]["assertVisible"]):
                raise RuntimeError((left, right))
            print(browser.version, scale, order, sequence)
        browser.close()


if __name__ == "__main__":
    main()
