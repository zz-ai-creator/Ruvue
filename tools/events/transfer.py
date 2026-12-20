"""Real browser drag data protection and cancellation. Event rates vary by backend."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def record(browser, vue):
    page = browser.new_page()
    page.set_content("""<style>body{margin:0}div{width:180px;height:60px}</style>
      <main id="app"><div draggable="true">Source</div><div>Target</div></main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
    page.evaluate("""vue=>{
        window.trace=[]
        const methods={
            veto(e){trace.push(['veto'])},
            log(e){
                const store=e.dataTransfer
                if(e.type==='dragstart'){
                    store.effectAllowed='copy'
                    store.setData('text/plain','payload')
                }
                if(e.type==='dragover')store.dropEffect='copy'
                trace.push([e.type,store.getData('text/plain'),store.dropEffect])
            }
        }
        const [source,target]=document.querySelectorAll('div')
        for(const [node,kind,mods,name] of [
            [source,'dragstart','.prevent.once','veto'],
            [source,'dragstart'],[source,'drag'],[source,'dragend'],
            [target,'dragenter'],[target,'dragover','.prevent'],[target,'drop','.prevent']
        ]){
            if(vue)node.setAttribute('v-on:'+kind+(mods||''),name||'log')
            else node.addEventListener(kind,e=>{
                if(mods?.includes('prevent'))e.preventDefault()
                methods[name||'log'](e)
            },{once:!!mods?.includes('once')})
        }
        if(vue)Vue.createApp({methods}).mount('#app')
    }""", vue)
    runs = []
    for cancel in (False, False, True):
        page.mouse.move(20, 20)
        page.mouse.down()
        for y in (40, 80, 90):
            page.mouse.move(40, y)
        if cancel:
            page.keyboard.press("Escape")
        page.mouse.up()
        page.evaluate("()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))")
        runs.append(page.evaluate("trace.splice(0)"))
    page.close()
    return runs


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        traces = [record(browser, vue) for vue in (False, True)]
        (OUT/"transfer.json").write_text(json.dumps(traces))
        print(browser.version, traces)
        browser.close()
    for veto, success, cancel in traces:
        assert [x[0] for x in veto] == ["veto","dragstart"]
        for rows in (success, cancel):
            assert rows[0][:2] == ["dragstart","payload"]
            assert any(x[0] == "dragover" for x in rows)
            assert all(not text for kind,text,_ in rows if kind not in ("dragstart","drop"))
        assert success[-2][:2] == ["drop","payload"]
        assert success[-1] == ["dragend","","copy"]
        assert not any(x[0] == "drop" for x in cancel)
        assert cancel[-1] == ["dragend","","none"]
