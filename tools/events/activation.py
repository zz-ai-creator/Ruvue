"""Compare native HTML and Vue pointer cancellation and double activation."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def record(browser, scale, vue, prevent):
    page = browser.new_page(device_scale_factor=scale)
    page.set_content("""<style>body{margin:0}button{width:100px;height:48px}</style>
        <main id="app"><button id="target">Select</button></main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
        assert page.evaluate("Vue.version") == "3.5.22"
    page.evaluate("""([vue, prevent])=>{
        window.trace=[];
        const record=e=>trace.push([e.type,e.detail,e.defaultPrevented,e.isTrusted]);
        for(const type of ['pointerdown','mousedown','pointerup','mouseup','click','dblclick']){
            if(vue) target.setAttribute('v-on:'+type+(prevent===type?'.prevent':''),'record');
            else target.addEventListener(type,e=>{
                if(type===prevent) e.preventDefault();
                record(e);
            });
        }
        if(vue) Vue.createApp({methods:{record}}).mount('#app');
    }""",[vue, prevent])
    page.mouse.dblclick(40, 20)
    result = page.evaluate("trace")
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
            for prevent in ["none", "pointerdown", "mousedown", "pointerup", "click"]:
                traces = [record(browser,scale,vue,prevent) for vue in [False,True]]
                (OUT / f"click-{scale}-{prevent}.json").write_text(json.dumps(traces))
                expected = []
                for count in (1,2):
                    for kind in ["pointerdown","mousedown","pointerup","mouseup","click"]:
                        if prevent == "pointerdown" and kind.startswith("mouse"):
                            continue
                        expected.append([kind,0 if kind.startswith("pointer") else count,kind==prevent,True])
                expected.append(["dblclick",2,False,True])
                assert traces[0] == traces[1] == expected, (prevent,traces)
            print(browser.version, scale, "ok")
        browser.close()
