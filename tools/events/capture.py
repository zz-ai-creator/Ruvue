"""Compare explicit and automatic pointer capture release against DOM and Vue."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def record(browser, vue):
    page = browser.new_page(device_scale_factor=1.25)
    page.set_content("""<style>body{margin:0}div{width:100px;height:60px}</style>
        <main id="app"><div>Hold</div><div>Release</div></main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
    page.evaluate("""vue=>{
        window.trace='Log'
        const methods={
            capture(e){ e.currentTarget.setPointerCapture(e.pointerId) },
            release(e){ e.currentTarget.releasePointerCapture(e.pointerId) },
            gained(){ trace+='G' }, lost(){ trace+='L' },
            up(){ trace+='U' }, moved(e){ if(e.clientX>100)trace+='M'+e.clientX }
        }
        document.querySelectorAll('div').forEach((node,i)=>{
            for(const [type,name] of Object.entries({
                pointerdown:'capture',pointermove:i?'release':'moved',
                pointerup:'up',gotpointercapture:'gained',lostpointercapture:'lost'
            })){
                if(vue) node.setAttribute('v-on:'+type,name)
                else node.addEventListener(type,methods[name])
            }
        })
        if(vue)Vue.createApp({methods}).mount('#app')
    }""", vue)
    rows = []
    for y, xs in [(20, [160]), (90, [180, 200])]:
        page.mouse.move(20, y)
        page.mouse.down()
        for x in xs:
            page.mouse.move(x, y)
            rows.append(page.evaluate("trace"))
        page.mouse.up()
        rows.append(page.evaluate("trace"))
    page.close()
    return rows


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        traces = [record(browser, vue) for vue in (False, True)]
        (OUT/"capture.json").write_text(json.dumps(traces))
        print(browser.version, traces)
        browser.close()
        assert traces[0] == traces[1] == [
            "LogGM160", "LogGM160UL", "LogGM160ULG", "LogGM160ULGL", "LogGM160ULGL"
        ]
