"""Check content, border, device pixels, display changes and unobserve."""
import argparse
import json
from boundary import OUT, sync_playwright


def probe(browser, scale):
    page=browser.new_page(device_scale_factor=scale)
    page.set_content('<div style="box-sizing:border-box;width:100px;height:40px;padding:4px;border:1px solid black"></div>')
    trace=page.evaluate("""async () => {
        const el=document.querySelector('div')
        const trace=[]
        const observer=new ResizeObserver(([e])=>{
            trace.push([e.contentRect.x,e.contentRect.width,e.borderBoxSize[0].inlineSize,
                        e.devicePixelContentBoxSize[0].inlineSize])
        })
        const settle=()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))
        observer.observe(el)
        await settle()
        el.style.transform='scale(2)'
        await settle()
        el.style.width='120px'
        await settle()
        el.style.display='none'
        await settle()
        el.style.display=''
        await settle()
        observer.disconnect()
        el.style.width='100px'
        await settle()
        return trace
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
        (OUT/"observe.json").write_text(json.dumps(traces))
    for scale,trace in enumerate(traces,1):
        wide=[4,110,120,110*scale]
        assert trace==[[4,90,100,90*scale],wide,[0,0,0,0],wide]
