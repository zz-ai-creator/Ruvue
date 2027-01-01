"""Compare native and synthetic listener order across Vue dynamic rebindings."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
here = Path(__file__).parent
fixture = (here / "MixedOrder.browser.html").read_text(encoding="utf8")
script = fixture.split('<script>', 1)[1].split("</script>", 1)[0]
buttons = fixture.split('<div data-viewport', 1)[1].split('>', 1)[1].split('<text>', 1)[0]
scenario = json.loads((here / "mixedorder.json").read_text(encoding="utf8"))
OUT.mkdir(exist_ok=True, parents=True)
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.set_content('<!doctype html><main id="app">'+buttons+'</main>')
    page.add_script_tag(path=str(VUE))
    page.evaluate("""()=>{
        const {ref}=Vue
    """ + script + """
        Vue.createApp({setup(){return {kind,record,fire,toggle}}}).mount("#app")
        window.readLog=()=>"Log"+log.value
    }""")
    trace = []
    for step in scenario:
        action, value = next(iter(step.items()))
        if action == "click":
            page.get_by_role("button", name=value, exact=True).click()
        elif action in ("pointerDown", "pointerUp"):
            page.mouse.move(*value)
            (page.mouse.down if action=="pointerDown" else page.mouse.up)()
        elif action == "assertVisible":
            trace.append(page.evaluate("readLog()"))
            assert trace[-1] == value, (trace, errors)
        else:
            raise AssertionError(step)
    assert not errors, errors
    result = {"browser":browser.version, "vue":page.evaluate("Vue.version"), "trace":trace}
    (OUT / "mixedorder-vue.json").write_text(json.dumps(result), encoding="utf8")
    print(result)
    browser.close()
