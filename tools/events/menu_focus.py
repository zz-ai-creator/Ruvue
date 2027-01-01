"""Check synchronous focus readback with real DOM controls and the Vue handler."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
fixture = Path(__file__).with_name("MenuDelegate.browser.html").read_text(encoding="utf8")
script = fixture.split('<script>', 1)[1].split("</script>", 1)[0]
buttons = fixture.split("<div data-viewport", 1)[1].split(">", 1)[1].split("<text>", 1)[0]
OUT.mkdir(exist_ok=True, parents=True)
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.set_content('<!doctype html><main id="app">' + buttons + '</main>')
    page.add_script_tag(path=str(VUE))
    page.evaluate("""()=>{
        const {ref}=Vue
    """ + script + """
        Vue.createApp({setup(){return {choose,record,follow,arrive,depart}}}).mount("#app")
        window.readLog=()=>log.value
        window.trace=[]
        document.addEventListener("focus",e=>trace.push(e.target.id),true)
    }""")
    page.locator("#copy").focus()
    page.locator("#delete").hover()
    result = page.evaluate("()=>[document.activeElement.id,readLog(),trace]")
    report = dict(browser=browser.version, result=result, errors=errors)
    (OUT / "menu-focus.json").write_text(json.dumps(report), encoding="utf8")
    print(report)
    assert not errors and result == ["delete", "BBFFBBFF", ["copy", "delete", "copy", "delete"]]
    browser.close()
