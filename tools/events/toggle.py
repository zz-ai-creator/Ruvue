"""Browser baselines for details and popover toggle event ordering."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def record(browser, vue):
    page = browser.new_page()
    page.set_content("""<main id="app"><details id="fold"><summary>More</summary><div>Body</div></details>
    <button id="opener" popovertarget="panel">Show</button><div id="panel" popover>Panel</div></main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
        assert page.evaluate("Vue.version") == "3.5.22"
    page.evaluate("""vue=>{
        window.trace=[];
        const record=e=>{
            if(e.type==='beforetoggle' && window.block) e.preventDefault();
            trace.push([e.target.id,e.type,e.oldState,e.newState,e.source?.id??null,e.bubbles,e.cancelable,e.defaultPrevented]);
        };
        for(const id of ["fold","panel"]) for(const type of ["beforetoggle","toggle"]){
            const node=document.getElementById(id);
            if(vue)node.setAttribute("v-on:"+type,"record");
            else node.addEventListener(type,record);
        }
        if(vue) Vue.createApp({methods:{record}}).mount('#app');
    }""",vue)
    page.click("summary")
    page.wait_for_function("trace.length===1")
    page.evaluate("()=>{fold.open=false;fold.open=true}")
    page.wait_for_function("trace.length===2")
    page.evaluate("window.block=true")
    page.click("#opener")
    assert not page.evaluate("panel.matches(':popover-open')")
    page.evaluate("window.block=false")
    page.click("#opener")
    page.wait_for_function("trace.length===5")
    page.evaluate("window.block=true")
    page.click("#opener")
    page.wait_for_function("trace.length===7")
    assert not page.evaluate("panel.matches(':popover-open')")
    result=page.evaluate("trace")
    page.close()
    return result


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--browser",required=True)
    args=parser.parse_args()
    OUT.mkdir(exist_ok=True,parents=True)
    with sync_playwright() as pw:
        browser=pw.chromium.launch(executable_path=args.browser)
        results=[record(browser,vue) for vue in [False,True]]
        (OUT/"toggle.json").write_text(json.dumps(results))
        assert results[0]==results[1]==[
            ["fold","toggle","closed","open",None,False,False,False],
            ["fold","toggle","open","open",None,False,False,False],
            ["panel","beforetoggle","closed","open","opener",False,True,True],
            ["panel","beforetoggle","closed","open","opener",False,True,False],
            ["panel","toggle","closed","open","opener",False,False,False],
            ["panel","beforetoggle","open","closed","opener",False,False,False],
            ["panel","toggle","open","closed","opener",False,False,False],
        ],results
        print(browser.version,results[0])
        browser.close()
