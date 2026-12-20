"""Check that an ARIA role alone neither adds a Tab stop nor synthesizes keys."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def record(browser, vue):
    page = browser.new_page()
    page.set_content("""<main id="app"><div id="root"><section role="group" id="panel">
        <div role="button" id="choose">Choose</div>
        <div tabindex="0" id="region">Region</div>
        <div role="button" tabindex="0" id="custom">Custom</div>
        <div tabindex="-1" id="skipped">Skipped</div>
        <button id="native">Native</button>
        </section></div></main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
        assert page.evaluate("Vue.version") == "3.5.22"
    page.evaluate("""vue=>{
        window.trace=[];
        const record=n=>trace.push(n);
        const check=e=>record(e.ctrlKey && e.shiftKey ? 'M':'N');
        for(const [node,capture,code] of [[root,true,1],[root,false,4],[panel,false,3],
                                           [custom,false,6],[native,false,0],[choose,false,0]]) {
            if(vue) node.setAttribute('v-on:click'+(capture?'.capture':''),code?'record('+code+')':'check');
            else node.addEventListener('click',code?()=>record(code):check,capture);
        }
        if(vue) Vue.createApp({methods:{record,check}}).mount('#app');
    }""", vue)
    results = []
    for name in ["region", "custom", "native"]:
        page.keyboard.press("Tab")
        assert page.evaluate("document.activeElement.id") == name
        if name != "region":
            for key in ["Enter", "Space"]:
                page.keyboard.press(key)
                results.append(page.evaluate("trace.join('')"))
    for mods in [["Control", "Shift"], []]:
        page.click("#choose", modifiers=mods)
        results.append(page.evaluate("trace.join('')"))
    page.close()
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        traces = [record(browser, vue) for vue in [False, True]]
        (OUT / "aria.json").write_text(json.dumps(traces))
        assert traces[0] == traces[1] == ["", "", "1N34", "1N341N34", "1N341N341M34", "1N341N341M341N34"], traces
        print(browser.version, traces[0])
        browser.close()
