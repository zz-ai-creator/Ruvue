"""Compare HTML and Vue propagation with the generated host scenarios."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def record(browser, scale, vue):
    page = browser.new_page(device_scale_factor=scale)
    page.set_content("""<main id="app"><div id="root"><section id="parentBox">
        <button id="pass">Pass</button><button id="stopBtn">Stop</button>
        </section></div></main>""")
    page.evaluate("window.trace=[]")
    if vue:
        page.add_script_tag(path=str(VUE))
        assert page.evaluate("Vue.version") == "3.5.22"
        page.evaluate("""()=>{
            root.setAttribute('v-on:click.capture','record(1)');
            root.setAttribute('v-on:click','record(4)');
            parentBox.setAttribute('v-on:click','record(3)');
            pass.setAttribute('v-on:click','record(2)');
            stopBtn.setAttribute('v-on:click.stop','record(5)');
            Vue.createApp({methods:{record(n){trace.push(n)}}}).mount('#app');
        }""")
    else:
        page.evaluate("""()=>{
            root.addEventListener('click',()=>trace.push(1),true);
            root.addEventListener('click',()=>trace.push(4));
            parentBox.addEventListener('click',()=>trace.push(3));
            pass.addEventListener('click',()=>trace.push(2));
            stopBtn.addEventListener('click',e=>{e.stopPropagation();trace.push(5)});
        }""")
    result = []
    for selector in ["#pass", "#stopBtn"]:
        page.click(selector)
        result.append(page.evaluate("trace.join('')"))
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
            traces = [record(browser, scale, vue) for vue in [False, True]]
            (OUT / f"propagation-{scale}.json").write_text(json.dumps(traces))
            assert traces[0] == traces[1] == ["1234", "123415"], traces
            print(browser.version, scale, traces[0])
        browser.close()
