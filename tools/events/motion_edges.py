"""Sample discrete animation frames without wall-clock scheduling jitter."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def sample(browser, vue, times):
    page = browser.new_page()
    page.set_content("""<style>@keyframes fade {from{opacity:0}to{opacity:1}}
        .play{animation:fade 100ms linear 3 paused}</style>
        <main><div></div></main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
        assert page.evaluate("Vue.version") == "3.5.22"
    trace = page.evaluate("""async ([vue,times])=>{
        const log=[]
        const record=e=>log.push([e.type,e.animationName,Math.round(e.elapsedTime*1000),e.pseudoElement])
        const el=document.querySelector("div")
        for(const type of ["animationstart","animationiteration","animationend","animationcancel"]){
            if(vue) el.setAttribute("v-on:"+type,"record")
            else el.addEventListener(type,record)
        }
        if(vue) Vue.createApp({methods:{record}}).mount("main")
        const node=document.querySelector("div")
        const frame=()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)))
        node.className="play"
        const animation=node.getAnimations()[0]
        await animation.ready
        await frame()
        for(const time of times){
            animation.currentTime=time
            await frame()
        }
        node.className=""
        await frame()
        return log
    }""",[vue,times])
    page.close()
    return trace


def transition(browser, vue):
    page = browser.new_page()
    page.set_content("""<style>div {opacity:1;transition:opacity 200ms linear 20ms}
        .flip{opacity:0}</style><main><div>Fade</div></main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
        assert page.evaluate("Vue.version") == "3.5.22"
    trace = page.evaluate("""async vue=>{
        const log=[]
        const record=e=>log.push([e.type,e.propertyName,Math.round(e.elapsedTime*1000),e.pseudoElement])
        const el=document.querySelector("div")
        for(const type of ["transitionrun","transitionstart","transitioncancel","transitionend"]){
            if(vue) el.setAttribute("v-on:"+type,"record")
            else el.addEventListener(type,record)
        }
        if(vue) Vue.createApp({methods:{record}}).mount("main")
        const node=document.querySelector("div")
        const frame=()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)))
        await frame()
        for (const time of [100,110]){
            node.classList.toggle("flip")
            const animation=node.getAnimations()[0]
            animation.pause()
            animation.currentTime=0
            await animation.ready
            await frame()
            animation.currentTime=time
            await frame()
        }
        return log
    }""",vue)
    page.close()
    return trace


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        traces = [sample(browser, vue, times) for vue in (False,True)
                  for times in ([110,210,350],[250,350],[350],[50])]
        transitions=[transition(browser, vue) for vue in (False,True)]
        print(browser.version,traces,transitions)
        browser.close()
    (OUT / "motion_edges.json").write_text(json.dumps(traces))
    (OUT / "transition_edges.json").write_text(json.dumps(transitions))
    assert transitions == [[["transition"+kind, "opacity", ms, ""] for kind,ms in
        [("run",0),("start",0),("cancel",80),("run",0),("start",0),("end",80)]]] * 2
    def event(kind, ms):
        return ["animation" + kind, "fade", ms, ""]
    start, end = event("start", 0), event("end", 300)
    assert traces == [
        [start, event("iteration", 100), event("iteration", 200), end],
        [start, event("iteration", 200), end],
        [start, end],
        [start, event("cancel", 50)],
    ] * 2
