"""Check capture, target offsets, scrollend and clamping in Chromium."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def probe(browser, scale, vue, wheel):
    page = browser.new_page(device_scale_factor=scale)
    page.set_content('<main><section><div style="width:200px;height:80px;overflow:auto">'
                     '<div style="width:400px;height:280px"></div></div></section></main>'
                     '<style>::-webkit-scrollbar { display:none }</style>')
    if vue:
        page.add_script_tag(path=str(VUE))
        assert page.evaluate("Vue.version") == "3.5.22"
    page.evaluate("""vue => {
      const outer = document.querySelector("section")
      window.log = []
      const record = e => log.push([e.type, e.target.scrollLeft, e.target.scrollTop, e.currentTarget.scrollTop])
      const unexpected = () => log.push("unexpected")
      for (const name of ["scroll", "scrollend"]) {
        if (vue) {
          outer.setAttribute("v-on:"+name+".capture","record")
          outer.setAttribute("v-on:"+name,"unexpected")
        } else {
          outer.addEventListener(name, record, true)
          outer.addEventListener(name, unexpected)
        }
      }
      if (vue) Vue.createApp({methods:{record,unexpected}}).mount("main")
    }""", vue)
    page.mouse.move(20,30)
    for count, dx, dy in [(2,40,60),(4,0,500),(None,0,500)]:
        if wheel:
            page.mouse.wheel(dx, dy)
        else:
            page.evaluate("([x,y]) => document.querySelector('div').scrollBy(x,y)", [dx,dy])
        if count:
            page.wait_for_function("n => log.length >= n", arg=count,timeout=3000)
    page.evaluate("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))")
    result = page.evaluate("log")
    page.close()
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        traces = [probe(browser, scale, vue, wheel) for scale in (1, 1.25, 2)
                  for vue in (False, True) for wheel in (False, True)]
        print(browser.version, traces)
        browser.close()
    (OUT / "scroll.json").write_text(json.dumps(traces))
    for trace in traces:
        assert trace == [[kind, 40, y, 0] for y in (60, 200) for kind in ("scroll", "scrollend")]
