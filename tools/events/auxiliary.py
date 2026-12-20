"""Check auxiliary button delivery on actual HTML and Vue targets."""
import argparse
import json

from boundary import OUT, VUE, sync_playwright


def probe(browser, scale, vue):
    page = browser.new_page(device_scale_factor=scale)
    page.set_content("""<style>body{margin:0} #box{display:flex} #box div{width:64px;height:64px}</style>
        <main id="app"><div id="box"><div id="a"></div><div id="b"></div></div></main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
        assert page.evaluate("Vue.version") == "3.5.22"
    page.evaluate("""vue=>{
        window.log=[];
        const record=e=>log.push([e.type,e.target.id,e.button,e.clientX,
            e.isTrusted,e.cancelable,e.bubbles,e.defaultPrevented]);
        if(vue){
            box.setAttribute('v-on:auxclick.prevent','record');
            Vue.createApp({methods:{record}}).mount('#app');
        }else box.addEventListener('auxclick', e=>{e.preventDefault();record(e)});
        document.addEventListener('contextmenu',e=>e.preventDefault());
    }""", vue)
    for button, x in [('middle', 40), ('right', 20), ('middle', 100)]:
        page.mouse.move(10, 10)
        page.mouse.down(button=button)
        page.mouse.move(x, 10)
        page.mouse.up(button=button)
    result = page.evaluate("log")
    page.close()
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        for scale in [1, 1.25, 2]:
            traces = [probe(browser, scale, vue) for vue in [False, True]]
            (OUT / f"auxiliary-{scale}.json").write_text(json.dumps(traces))
            assert traces[0] == traces[1] == [
                ["auxclick", target, button, x, True, True, True, True]
                for target, button, x in [("a", 1, 40), ("a", 2, 20), ("box", 1, 100)]
            ], traces
            print(browser.version, scale, "ok")
        browser.close()
