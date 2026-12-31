"""Exercise the same detached animation cancellation with DOM and Vue listeners."""
import argparse
import json
from pathlib import Path
from boundary import OUT, VUE, sync_playwright


def run(browser, vue):
    page = browser.new_page()
    source = Path(__file__).with_name("DetachedPath.browser.html").read_text(encoding="utf8")
    setup = source.split("</script>")[0].split(">", 1)[1]
    template = source.split("<template>")[1].split("</template>")[0]
    style = source.split("<style>")[1].split("</style>")[0]
    page.set_content(f"<style>{style} .box{{animation-play-state:paused}}</style><main></main>")
    if vue:
        page.add_script_tag(path=str(VUE))
    result = page.evaluate("""async ([vue,setup,template])=>{
        let read
        if(vue){
            const init=new Function("const {ref}=Vue;"+setup+"\\nreturn {log,stopped,record,stop,unexpected}")
            Vue.createApp({setup:init,template}).mount("main")
            read=()=>document.querySelector("text").textContent
        }else{
            const main=document.querySelector("main")
            main.innerHTML=template
            const panel=document.getElementById("panel")
            const log=[]
            const record=e=>{
                const path=e.composedPath()
                if(path.length!==2 || path[0]!==e.target || path[1]!==panel ||
                   Math.round(e.elapsedTime*1000)!==50) log.push("X")
                log.push(path.indexOf(e.currentTarget))
            }
            main.addEventListener("animationcancel",record)
            panel.addEventListener("animationcancel",record,true)
            panel.addEventListener("animationcancel",record)
            document.getElementById("leaf").addEventListener("animationcancel",record)
            document.querySelector("button").onclick=()=>panel.remove()
            read=()=>"Log"+log.join("")+"!"
        }
        const animation=document.getElementById("leaf").getAnimations()[0]
        await animation.ready
        animation.currentTime=50
        const frame=()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))
        await frame()
        document.querySelector("button").click()
        await frame()
        return read()
    }""", [vue, setup, template])
    page.close()
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    with sync_playwright() as pw:
        chrome = pw.chromium.launch(executable_path=args.browser)
        traces = [run(chrome, vue) for vue in (False, True)]
        print(chrome.version, traces)
        OUT.mkdir(parents=True, exist_ok=True)
        (OUT / "detached-path.json").write_text(json.dumps(traces), encoding="utf8")
        chrome.close()
    assert traces == ["Log101!", "Log101!"], traces
