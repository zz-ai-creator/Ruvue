"""A detached reference must not alias a replacement with the same HTML id."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
fixture = Path(__file__).with_name("DetachedFocus.browser.html").read_text(encoding="utf8")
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
        Vue.createApp({setup(){return {shown,toggle,probe}}}).mount("#app")
        window.read=()=>[log.value,document.activeElement.id,saved.isConnected]
    }""")
    trace = []
    page.locator("#controller").click()
    for _ in range(2):
        page.locator("#controller").click()
        page.locator("#check").focus()
        page.keyboard.press("Enter")
        trace.append(page.evaluate("read()"))
    report = dict(browser=browser.version, trace=trace, errors=errors)
    (OUT / "detached-focus.json").write_text(json.dumps(report), encoding="utf8")
    print(report)
    assert not errors and trace == [["K","check",False],["KK","entry",False]]
    browser.close()
