"""Window Event oracle, including a no-op viewport assignment."""
import argparse
import json
from boundary import OUT, sync_playwright


def sample(page):
    page.evaluate("() => new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))")
    return page.evaluate("trace")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        page = browser.new_page(viewport={"width":240,"height":160})
        page.set_content("<div style='width:100vw;height:100vh'></div>")
        page.evaluate("() => new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))")
        page.evaluate("""()=>{
            window.trace=[]
            window.addEventListener('resize',e=>trace.push([e.target===window,
                e.constructor.name,"detail" in e,e.bubbles,e.cancelable]))
            document.querySelector('div').addEventListener('resize',()=>trace.push('unexpected'))
        }""")
        traces = [sample(page)]
        for w,h in [(240,160),(280,160),(280,160),(280,190)]:
            page.set_viewport_size({"width":w,"height":h})
            traces.append(sample(page))
        (OUT/"resize.json").write_text(json.dumps(traces))
        print(browser.version, traces)
        browser.close()
    expected = [True, "Event", False, False, False]
    assert traces == [[], [], [expected], [expected], [expected, expected]]
