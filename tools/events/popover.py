"""Replay the popover cancellation trace against HTML and Vue."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
steps = json.loads(Path(__file__).with_suffix(".json").read_text())
OUT.mkdir(exist_ok=True, parents=True)
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    for framework in ("html", "vue"):
        page = browser.new_page()
        page.set_content("""<main><div @beforetoggle.capture="capture" @beforetoggle="unexpected" @toggle="unexpected">
          <button id="show" type="button" popovertarget="p" @click.prevent.once="veto">Open</button>
          <section id="p" popover="auto" @beforetoggle.prevent.once="veto" @beforetoggle="before" @toggle="changed">
            <button id="hide" type="button" popovertarget="p" popovertargetaction="hide">Close</button>
          </section>
        </div></main>""")
        page.evaluate("""() => {
          window.trace="Log"
          window.methods={
            veto(){trace+="V"}, capture(){trace+="C"}, unexpected(){trace+="X"},
            before(e){trace+=e.source.id;trace+=e.cancelable?(e.defaultPrevented?"P":"O"):(e.defaultPrevented?"X":"H")},
            changed(e){trace+=" "+e.oldState+"-"+e.newState+e.source.id}
          }
        }""")
        if framework == "vue":
            page.add_script_tag(path=str(VUE))
            page.evaluate("() => { Vue.createApp({methods}).mount('main') }")
        else:
            page.evaluate("""() => {
              const panel=document.querySelector("section"), parent=panel.parentElement
              function stop(e){e.preventDefault();methods.veto()}
              parent.addEventListener("beforetoggle",methods.capture,true)
              parent.addEventListener("beforetoggle",methods.unexpected)
              parent.addEventListener("toggle",methods.unexpected)
              document.querySelector("button").addEventListener("click",stop,{once:true})
              panel.addEventListener("beforetoggle",stop,{once:true})
              panel.addEventListener("beforetoggle",methods.before)
              panel.addEventListener("toggle",methods.changed)
            }""")
        traces = []
        for action in steps:
            if "click" in action:
                page.get_by_text(action["click"], exact=True).click()
                page.evaluate("() => new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r())))")
                traces.append(page.evaluate("trace"))
            elif "assertHidden" in action or action.get("assertVisible") == "Close":
                assert page.locator("#p").is_visible() == ("assertVisible" in action)
            else:
                assert traces[-1] == action["assertVisible"], (framework,traces)
        (OUT / f"popover-{framework}.json").write_text(json.dumps(traces))
        print(browser.version,framework,traces)
        page.close()
    browser.close()
