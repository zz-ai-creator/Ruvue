"""Browser defaults for authored links, disabled sources and images."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def record(browser, vue):
    page = browser.new_page(device_scale_factor=1.25)
    page.set_content("""<style>body{margin:0}a,img{display:block;width:180px;height:60px}</style>
       <main id="app">
         <a href="https://example.org/demo">Link</a>
         <a href="https://example.org/off" draggable="false">Off</a>
         <img src="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg'/%3E">
       </main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
    page.evaluate("""vue=>{
        window.trace=[]
        document.addEventListener('click',e=>e.preventDefault())
        function begin(e){
            e.preventDefault()
            const data=e.dataTransfer
            trace.push([e.target.tagName,[...data.types],data.getData('URL'),data.getData('text')])
        }
        if(vue){
            document.querySelectorAll('a,img').forEach(n=>n.setAttribute('v-on:dragstart','begin'))
            Vue.createApp({methods:{begin}}).mount('#app')
        }else document.addEventListener('dragstart',begin)
    }""", vue)
    page.wait_for_function("document.images[0].complete")
    for y in (10, 70, 130):
        page.mouse.move(12, y)
        page.mouse.down()
        page.mouse.move(64, y, steps=3)
        page.mouse.up()
    rows = page.evaluate("trace")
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
        (OUT/"autodrag.json").write_text(json.dumps(traces))
        print(browser.version, traces)
        browser.close()
    assert traces[0] == traces[1]
    link, image = traces[0]
    assert link == ["A", ["text/uri-list","text/plain","text/html"],
                    "https://example.org/demo","https://example.org/demo"]
    assert image[:2] == ["IMG", ["text/uri-list","text/html","Files"]]
    assert image[2].startswith("data:image/svg+xml,") and image[3] == ""
