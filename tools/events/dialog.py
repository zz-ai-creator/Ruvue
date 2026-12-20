"""Nested modal cancel and close on genuine HTMLDialogElements."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def record(browser, vue):
    page = browser.new_page()
    page.set_content("""<main id="app">
      <button id="launch">Open</button>
      <dialog id="outer"><div>
        <button id="more">More</button>
        <button id="done">Done</button>
        <dialog id="inner"><button id="inside">Inside</button></dialog>
      </div></dialog>
    </main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
    page.evaluate("""vue=>{
        window.trace=""
        const methods={
            show(){document.getElementById('outer').showModal()},
            more(){document.getElementById('inner').showModal()},
            done(){document.getElementById('outer').close()},
            capture(){trace+='A'},unexpected(){trace+='X'},
            request(){trace+='R'},closed(){trace+='C'},outerClosed(){trace+='O'},
            block(){trace+='B'}
        }
        for(const [id,kind,method,mods] of [
          ['app','cancel','capture','.capture'],['app','cancel','unexpected'],
          ['app','close','unexpected'],['launch','click','show'],
          ['more','click','more'],['done','click','done'],
          ['outer','close','outerClosed'],['inner','cancel','block','.prevent.once'],
          ['inner','cancel','request'],['inner','close','closed']
        ]){
            const node=document.getElementById(id)
            if(vue && id!=='app')node.setAttribute('v-on:'+kind+(mods||''),method)
            else node.addEventListener(kind,e=>{
                if(mods?.includes('prevent'))e.preventDefault()
                methods[method]()
            },{capture:!!mods?.includes('capture'),once:!!mods?.includes('once')})
        }
        if(vue)Vue.createApp({methods}).mount('#app')
    }""", vue)
    rows = []
    for key, focus, result in [
        ("Tab","launch",""), ("Enter","more",""), ("Enter","inside",""),
        ("Escape","inside","ABR"), ("Escape","more","ABRARC"),
        ("Escape","launch","ABRARCAO"),
    ]:
        page.keyboard.press(key)
        page.wait_for_function("s=>trace.length>=s", arg=len(result), timeout=2000)
        row = page.evaluate("[document.activeElement.id,trace]")
        assert row == [focus,result], row
        rows.append(row)
    page.click("#launch")
    page.click("#done")
    page.wait_for_function("trace.length>=9", timeout=2000)
    rows.append(page.evaluate("[document.activeElement.id,trace]"))
    assert rows[-1] == ["launch","ABRARCAOO"], rows
    page.close()
    return rows


def anchored(browser):
    page = browser.new_page()
    page.set_content("""<button popovertarget="popup">Details</button>
        <dialog popover="auto" id="popup">
          <button popovertarget="popup" popovertargetaction="hide">Hide</button>
        </dialog>""")
    page.evaluate("""()=>{
        window.trace=[]
        const popup=document.querySelector('dialog')
        for(const kind of ['toggle','cancel','close']){
            popup.addEventListener(kind,e=>trace.push([e.type,e.oldState,e.newState,e.bubbles]))
        }
    }""")
    for i in range(2):
        page.get_by_text("Details").click()
        page.wait_for_function("n=>trace.length>=n",arg=2*i+1,timeout=2000)
        if i == 0:
            page.get_by_text("Hide").click()
        else:
            page.keyboard.press("Escape")
        page.wait_for_function("n=>trace.length>=n",arg=2*i+2,timeout=2000)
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
        (OUT/"dialog.json").write_text(json.dumps(traces))
        assert traces[0] == traces[1]
        print(browser.version, traces[0])
        popover = anchored(browser)
        (OUT/"anchor-toggle.json").write_text(json.dumps(popover))
        print(popover)
        assert popover == [["toggle","closed","open",False],["toggle","open","closed",False]]*2
        browser.close()
