"""Check edge contact, clipping, thresholds and explicit scroll roots."""
import argparse
import json
from boundary import OUT, sync_playwright


def probe(browser, scale):
    page=browser.new_page(device_scale_factor=scale)
    page.set_content('<div style="position:relative;overflow:hidden;width:100px;height:40px"><div style="position:absolute;left:100px;top:0;width:40px;height:40px"></div></div>')
    trace=page.evaluate("""async () => {
        const root=document.querySelector('div'), el=root.firstChild
        const trace=[], scroll=[]
        const observer=new IntersectionObserver(([e])=>{
            trace.push([e.isIntersecting,e.intersectionRatio])
        },{threshold:[1,.5,0]})
        const settle=()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>requestAnimationFrame(r))))
        observer.observe(el)
        await settle()
        el.style.left='80px'
        await settle()
        el.style.display='none'
        await settle()
        el.style.display=''
        await settle()
        observer.disconnect()
        el.style.left='100px'
        const explicit=new IntersectionObserver(([e])=>{
            scroll.push([e.isIntersecting,e.intersectionRatio,e.rootBounds.width])
        },{root,rootMargin:'0px 10%',threshold:[0,.5,1]})
        explicit.observe(el)
        await settle()
        root.scrollLeft=10
        await settle()
        root.scrollLeft=30
        await settle()
        return [trace,scroll]
    }""")
    page.close()
    return trace


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--browser",required=True)
    args=parser.parse_args()
    OUT.mkdir(exist_ok=True,parents=True)
    with sync_playwright() as pw:
        traces=[]
        for scale in (1,2):
            # Page emulation alone leaves Chrome's device content box at host scale.
            browser=pw.chromium.launch(executable_path=args.browser,
                args=[f"--force-device-scale-factor={scale}"])
            traces.append(probe(browser,scale))
            print(browser.version,scale,traces[-1])
            browser.close()
        (OUT/"intersection.json").write_text(json.dumps(traces))
    for trace,scroll in traces:
        assert trace==[[True,0],[True,.5],[False,0],[True,.5]]
        assert scroll==[[True,.25,120],[True,.5,120],[True,1,120]]
