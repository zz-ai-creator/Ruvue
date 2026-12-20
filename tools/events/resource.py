"""Non-bubbling image events, stale request suppression and once semantics."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def record(browser, vue):
    page = browser.new_page()
    page.set_content('<main id="app"><div><img id="photo"></div></main>')
    if vue:
        page.add_script_tag(path=str(VUE))
    result = page.evaluate("""async vue=>{
        const trace=[]
        const parent=document.querySelector('div')
        const image=document.querySelector('img')
        function capture(e){trace.push([e.type,e.target.id,e.eventPhase,e.bubbles,e.cancelable])}
        function target(e){trace.push([e.type,'target',e.eventPhase])}
        function bad(){trace.push('unexpected')}
        for(const type of ['load','error','abort']){
            if(vue){
                parent.setAttribute('v-on:'+type+'.capture','capture')
                parent.setAttribute('v-on:'+type,'bad')
                image.setAttribute('v-on:'+type+(type==='load'?'.once':''),'target')
            }else{
                parent.addEventListener(type,capture,true)
                parent.addEventListener(type,bad)
                image.addEventListener(type,target,{once:type==='load'})
            }
        }
        if(vue)Vue.createApp({methods:{capture,target,bad}}).mount('#app')
        const img=document.querySelector('img')
        const ok="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='1' height='1'/%3E"
        const invalid='data:image/png,invalid'
        for(const src of [ok,invalid,ok]){
            await new Promise(resolve=>{
                img.addEventListener(src===ok?'load':'error',resolve,{once:true})
                if(!trace.length)img.src=invalid
                img.src=src
            })
        }
        await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)))
        return trace
    }""", vue)
    page.close()
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        traces = [record(browser, vue) for vue in (False, True)]
        (OUT/"resource.json").write_text(json.dumps(traces))
        print(browser.version, traces)
        browser.close()
    load = ["load", "photo", 1, False, False]
    error = ["error", "photo", 1, False, False]
    expected = [load, ["load", "target", 2], error, ["error", "target", 2], load]
    assert traces == [expected, expected]
