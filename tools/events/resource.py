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


def shared(browser, vue):
    """Hold a shared response until one consumer has switched to a broken URL."""
    page = browser.new_page()
    page.set_content('<main><img id="a"><img id="b"></main>')
    if vue:
        page.add_script_tag(path=str(VUE))
    pending = []
    page.route("https://fixture.invalid/shared.svg", lambda route: pending.append(route))
    page.evaluate("""vue=>{
        window.trace=[]
        function record(e){trace.push([e.target.id,e.type])}
        for(const img of document.images){
            for(const name of ['load','error','abort']){
                if(vue)img.setAttribute('v-on:'+name,'record')
                else img.addEventListener(name,record)
            }
        }
        if(vue)Vue.createApp({methods:{record}}).mount('main')
        for(const img of document.images)img.src='https://fixture.invalid/shared.svg'
    }""", vue)
    # A Playwright round trip ensures the intercepted request reached the handler.
    for _ in range(120):
        if pending:
            break
        page.evaluate("()=>new Promise(requestAnimationFrame)")
    assert len(pending) == 1
    page.evaluate("""()=>{document.querySelector('#a').src='data:image/png,invalid'}""")
    page.wait_for_function("trace.length>0")
    pending[0].fulfill(content_type="image/svg+xml",body='<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"/>')
    page.wait_for_function("document.querySelector('#b').complete && trace.length>=2")
    result = page.evaluate("""async ()=>{
        await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))
        return [trace,...Array.from(document.images,img=>img.naturalWidth)]
    }""")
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
        switches = [shared(browser, vue) for vue in (False, True)]
        (OUT/"shared-resource.json").write_text(json.dumps(switches))
        print(browser.version, traces, switches)
        assert switches == [[[["a","error"],["b","load"]],0,2]] * 2
        browser.close()
    load = ["load", "photo", 1, False, False]
    error = ["error", "photo", 1, False, False]
    expected = [load, ["load", "target", 2], error, ["error", "target", 2], load]
    assert traces == [expected, expected]
