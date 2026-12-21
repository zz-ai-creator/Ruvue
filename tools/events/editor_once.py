"""Compare once and capture at a text input with a real keyboard."""
import argparse
import json

from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
OUT.mkdir(exist_ok=True, parents=True)

with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    for runtime in ("html", "vue"):
        page = browser.new_page()
        page.set_content("<main><input><button>Next</button></main>")
        if runtime == "vue":
            page.add_script_tag(path=str(VUE))
            assert page.evaluate("Vue.version") == "3.5.22"
        page.evaluate("""runtime => {
            window.calls = []
            function edit(e) {
                calls.push([e.target.value, e.inputType, e.eventPhase])
            }
            if (runtime === "vue") {
                Vue.createApp({
                    data: () => ({title: ""}),
                    methods: { accept(e) { edit(e); this.title=e.target.value } },
                    template: '<input :value="title" @input.capture.once="accept"><button>Next</button>'
                }).mount("main")
            } else {
                document.querySelector("input").addEventListener("input", edit, {capture:true, once:true})
            }
            document.querySelector("input").addEventListener("change", e => calls.push(["change",e.target.value]))
        }""", runtime)
        field = page.locator("input")
        for char in ("A", "B"):
            field.focus()
            page.keyboard.press("End")
            page.keyboard.type(char)
            page.keyboard.press("Tab")
        result = page.evaluate("calls")
        print(browser.version, runtime, result)
        (OUT / f"editor-once-{runtime}.json").write_text(json.dumps(result))
        assert result == [["A", "insertText", 2], ["change", "A"], ["change", "AB"]]
        page.close()
    browser.close()
