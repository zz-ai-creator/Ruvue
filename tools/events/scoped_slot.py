"""Confirm Vue slot prop routing and listener order with real Tab navigation."""
import argparse
import json

from boundary import OUT, VUE, sync_playwright

if not __debug__:
    raise RuntimeError("Assertions required")
parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
OUT.mkdir(exist_ok=True, parents=True)

with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.set_content('<!doctype html><main id="app"></main>')
    page.add_script_tag(path=str(VUE))
    page.evaluate("""() => {
        window.log = "";
        const Provider = {
            emits: ["observed"],
            template: `<div><slot :aria-label="'Save document'" @focus="$emit('observed')"/></div>`
        };
        const Leaf = {
            props: ["ariaLabel"],
            template: `<button :aria-label="ariaLabel"><slot/></button>`
        };
        Vue.createApp({
            components: { Provider, Leaf },
            methods: { add(s) { window.log += s } },
            template: `<Provider @observed="add('P')"><template #default="trigger">
                <Leaf v-bind="trigger" @focus="add('A')">First</Leaf>
            </template></Provider>
            <Provider @observed="add('P')"><template #default="trigger">
                <button @focus="add('A')" v-bind="trigger">Second</button>
            </template></Provider>
            <Provider @observed="add('P')"><button>Other</button></Provider>`
        }).mount("#app");
    }""")
    trace = []
    for _ in range(3):
        page.keyboard.press("Tab")
        trace.append(page.evaluate("""() => [
            document.activeElement.textContent, document.activeElement.getAttribute('aria-label'), log
        ]"""))
    result = dict(browser=browser.version, vue=page.evaluate("Vue.version"), trace=trace)
    (OUT / "scoped-slot-vue.json").write_text(json.dumps(result), encoding="utf8")
    print(result)
    assert not errors, errors
    assert trace == [
        ["First", "Save document", "PA"],
        ["Second", "Save document", "PAAP"],
        ["Other", None, "PAAP"],
    ]
    browser.close()
