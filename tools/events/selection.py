"""Check text selection at Unicode boundaries using real keyboard input."""
import argparse
import json
from pathlib import Path

from playwright.sync_api import sync_playwright

OUT = Path(__file__).resolve().parents[2] / "target/event-matrix"
KEYS = ["End", "Shift+ArrowLeft", "Shift+ArrowLeft", "ArrowRight", "Home"]
EXPECTED = [(4,4), (3,4), (1,4), (4,4), (0,0)]


VUE = OUT.parent / "m21/vue/node_modules/vue/dist/vue.global.prod.js"


def record(browser, vue):
    page = browser.new_page()
    page.set_content('<input value="A&#x1f600;&#x4e2d;">')
    if vue:
        page.add_script_tag(path=str(VUE))
        if page.evaluate("Vue.version") != "3.5.22":
            raise RuntimeError("Expected Vue 3.5.22")
    page.evaluate("""vue => {
        window.events=[];
        const collect=e=>{
                if(e.target.tagName==='INPUT') events.push({
                    type:e.type,start:e.target.selectionStart,end:e.target.selectionEnd,
                    bubbles:e.bubbles,cancelable:e.cancelable,trusted:e.isTrusted
                })
        };
        if(vue){
            const input=document.querySelector('input');
            input.setAttribute('v-on:select','collect');
            input.setAttribute('v-on:selectionchange','collect');
            Vue.createApp({methods:{collect}}).mount(document.body);
        }else{
            for(const type of ['select','selectionchange']) document.addEventListener(type, collect)
        }
    }""",vue)
    page.keyboard.press("Tab")
    page.wait_for_function("events.some(e=>e.type==='selectionchange')")
    page.evaluate("events.splice(0)")
    result=[]
    for key in KEYS:
        page.keyboard.press(key)
        page.wait_for_function("events.some(e=>e.type==='selectionchange')")
        page.evaluate("new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve())))")
        result.append(page.evaluate("events.splice(0)"))
    page.mouse.move(10, 16)
    page.mouse.down()
    page.mouse.move(145, 16)
    page.wait_for_function("events.some(e=>e.type==='selectionchange' && e.start===0 && e.end===4)")
    result.append(page.evaluate("events.splice(0)"))
    page.mouse.up()
    page.wait_for_function("events.some(e=>e.type==='select')", timeout=3000)
    result.append(page.evaluate("events.splice(0)"))
    page.close()
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        result = record(browser, False)
        vue = record(browser, True)
        (OUT / "selection-chrome.json").write_text(json.dumps({
            "browser":browser.version,"keys":KEYS,"html":result,"vue":vue
        },indent=2),encoding="utf8")
        if result!=vue:
            raise RuntimeError((result,vue))
        for (start,end), batch in zip(EXPECTED,result[:-2],strict=True):
            kinds = ["selectionchange"] if start==end else ["select","selectionchange"]
            if [e["type"] for e in batch]!=kinds or any(
                (e["start"],e["end"])!=(start,end) or not e["trusted"] or
                not e["bubbles"] or e["cancelable"] for e in batch
            ):
                raise RuntimeError(batch)
        for batch,kind in zip(result[-2:],["selectionchange","select"],strict=True):
            if [(e["type"],e["start"],e["end"],e["trusted"]) for e in batch]!=[(kind,0,4,True)]:
                raise RuntimeError(batch)
        print(browser.version, EXPECTED, "drag selectionchange -> release select")
        browser.close()


if __name__ == "__main__":
    main()
