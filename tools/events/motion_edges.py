"""Sample discrete animation frames without wall-clock scheduling jitter."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def sample(browser, vue, times, reduce=False):
    page = browser.new_page(reduced_motion="no-preference")
    page.set_content("""<style>@keyframes fade {from{opacity:0}to{opacity:1}}
        .play{animation:fade 100ms linear 3 paused}
        @media (prefers-reduced-motion:reduce){.play{animation:none}}</style>
        <main><div></div></main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
        assert page.evaluate("Vue.version") == "3.5.22"
    if reduce:
        page.expose_function("motion", lambda mode: page.emulate_media(reduced_motion=mode))
    trace = page.evaluate("""async ([vue,times,reduce])=>{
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
        if(reduce){
            await motion("reduce")
            await frame()
            if(node.getAnimations().length) throw Error("animation still active")
            await motion("no-preference")
            await frame()
            node.getAnimations()[0].currentTime=350
            await frame()
        }
        node.className=""
        await frame()
        return log
    }""",[vue,times,reduce])
    page.close()
    return trace


def removal(browser, vue, hide):
    page = browser.new_page()
    page.set_content("""<style>@keyframes fade{from{opacity:0}to{opacity:1}}
      .play{animation:fade 300ms linear paused}</style><main><section><div></div></section></main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
        assert page.evaluate("Vue.version") == "3.5.22"
    trace=page.evaluate("""async ([vue,hide])=>{
        const log=[]
        const record=e=>log.push([e.currentTarget.tagName,Math.round(e.elapsedTime*1000)])
        for(const node of document.querySelectorAll('main,section,div')){
            if(vue) node.setAttribute("v-on:animationcancel","record")
            else node.addEventListener("animationcancel",record)
        }
        let app
        if(vue){
            document.querySelector("section").setAttribute(hide?"v-show":"v-if","shown")
            app=Vue.createApp({data:()=>({shown:true}),methods:{record}}).mount("body")
        }
        const section=document.querySelector("section")
        const el=section.firstChild
        el.className="play"
        const animation=el.getAnimations()[0]
        await animation.ready
        animation.currentTime=50
        const frame=()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))
        await frame()
        if(vue) app.shown=false
        else if(hide) section.style.display="none"
        else section.remove()
        await frame()
        return log
    }""",[vue,hide])
    page.close()
    return trace


def live_cancel(browser, pseudo):
    """Observe clocks without pausing or seeking. Wall time is diagnostic only."""
    page = browser.new_page()
    page.set_content(f"""<style>@keyframes fade{{from{{opacity:0}}to{{opacity:1}}}}
        .box{pseudo}{{content:"";animation:fade 10s linear 200ms}}</style><div></div>""")
    result = page.evaluate("""()=>new Promise((resolve,reject)=>{
        const node=document.querySelector("div")
        const timer=setTimeout(()=>reject(Error("no cancellation")),5000)
        let observed
        node.onanimationstart=()=>setTimeout(()=>{
            const a=node.getAnimations({subtree:true})[0]
            observed={clockMs:a.currentTime,activeMs:a.effect.getComputedTiming().progress*10000}
            node.className=""
        },50)
        node.onanimationcancel=e=>{
            clearTimeout(timer)
            resolve({...observed,pseudo:e.pseudoElement,reportedMs:e.elapsedTime*1000})
        }
        node.className="box"
    })""")
    page.close()
    return result


def pseudo_animation(browser, vue):
    page = browser.new_page()
    page.set_content("""<style>@keyframes fade{from{opacity:0}to{opacity:1}}
        .box::before{content:"";animation:fade 100ms linear paused}
        .box::after{content:"";animation:fade 100ms linear 200ms paused}
        .box.stopped::after{animation:none}</style><main><div></div></main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
    trace = page.evaluate("""async vue=>{
        const log=[]
        const record=e=>log.push([e.type,e.animationName,Math.round(e.elapsedTime*1000),e.pseudoElement,e.target===e.currentTarget])
        const el=document.querySelector('div')
        for(const type of ['animationstart','animationend','animationcancel']){
            if(vue) el.setAttribute('v-on:'+type+'.self','record')
            else el.addEventListener(type,record)
        }
        if(vue) Vue.createApp({methods:{record}}).mount('main')
        const node=document.querySelector('div')
        const frame=()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)))
        node.className='box'
        const animations=node.getAnimations({subtree:true})
        await Promise.all(animations.map(a=>a.ready))
        await frame()
        for (const time of [150,250]){
            for (const a of animations) a.currentTime=time
            await frame()
        }
        node.classList.add('stopped')
        await frame()
        return log
    }""",vue)
    page.close()
    return trace


def transition(browser, vue, pseudo=False):
    page = browser.new_page()
    page.set_content("""<style>div {opacity:1;transition:opacity 200ms linear 20ms}
        .flip{opacity:0}</style><main><div>Fade</div></main>""")
    if pseudo:
        page.set_content("""<style>div::after{content:"";opacity:1;transition:opacity 200ms linear 20ms}
            .flip::after{opacity:0}</style><main><div>Fade</div></main>""")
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
            const animation=node.getAnimations({subtree:true})[0]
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
        removals=[removal(browser,vue,hide) for vue in (False,True) for hide in (False,True)]
        reduced=[sample(browser,vue,[50],True) for vue in (False,True)]
        print(browser.version,traces,transitions,removals,reduced)
        pseudo=[pseudo_animation(browser,v) for v in (False,True)]
        pseudo_transitions=[transition(browser,v,True) for v in (False,True)]
        live=[live_cancel(browser,side) for side in ("","::after")]
        (OUT/"live_cancel.json").write_text(json.dumps(live))
        (OUT/"pseudo_edges.json").write_text(json.dumps([pseudo,pseudo_transitions]))
        browser.close()
    (OUT / "motion_edges.json").write_text(json.dumps(traces))
    (OUT / "transition_edges.json").write_text(json.dumps(transitions))
    assert transitions == [[["transition"+kind, "opacity", ms, ""] for kind,ms in
        [("run",0),("start",0),("cancel",80),("run",0),("start",0),("end",80)]]] * 2
    (OUT / "removal_edges.json").write_text(json.dumps(removals))
    detached=[["DIV",50],["SECTION",50]]
    assert removals==[detached, detached+[["MAIN",50]]] * 2
    def event(kind, ms):
        return ["animation" + kind, "fade", ms, ""]
    start, end = event("start", 0), event("end", 300)
    (OUT / "reduced_edges.json").write_text(json.dumps(reduced))
    assert reduced == [[start, event("cancel",50), start, end]] * 2
    assert traces == [
        [start, event("iteration", 100), event("iteration", 200), end],
        [start, event("iteration", 200), end],
        [start, end],
        [start, event("cancel", 50)],
    ] * 2
    assert pseudo_transitions == [[[*row[:3],"::after"] for row in trace] for trace in transitions]
    assert pseudo == [[["animation"+kind,"fade",ms,"::"+side,True] for kind,ms,side in [
        ("start",0,"before"),("end",100,"before"),("start",0,"after"),("cancel",50,"after")]]] * 2, pseudo
