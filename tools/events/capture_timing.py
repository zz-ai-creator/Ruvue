"""Record trusted input and synchronous dispatch against the same Vue component."""
import argparse
import json
from pathlib import Path
from boundary import VUE, OUT, sync_playwright


def observe(browser, trusted, *, render_log=True):
    page = browser.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.set_content("<main></main>")
    page.add_script_tag(path=str(VUE))
    source = Path(__file__).with_name("ReactiveCapture.browser.html").read_text(encoding="utf-8")
    script = source.split("</script>")[0].split(">",1)[1]
    template = source.split("<template>")[1].split("</template>")[0]
    if not render_log:
        assert template.count("{{ log }}") == 1
        template = template.replace("{{ log }}", "")
    page.evaluate(r"""([script,template])=>{
        const make = new Function("const {ref}=Vue;" + script + "\nreturn {title,log,see}")
        const state = make()
        const handle = state.see
        window.events = []
        const record = (at, e) => events.push({
            at, trusted:e.isTrusted, type:e.inputType, model:state.title.value,
            input:e.target.value, rendered:document.querySelector("text").textContent,
            log:state.log.value
        })
        state.see = e => {
            record("listener",e)
            handle(e)
            queueMicrotask(() => record("microtask",e))
        }
        Vue.createApp({setup:()=>state,template}).mount("main")
        window.applyInput = value => {
            const el = document.querySelector("input")
            el.value = value
            el.dispatchEvent(new InputEvent("input",{
                inputType:value ? "insertText" : "deleteContentBackward",
                data:value || null, bubbles:true, composed:true
            }))
        }
    }""", [script,template])
    page.get_by_label("Title").focus()
    if trusted:
        page.keyboard.type("a")
        page.keyboard.press("Backspace")
    else:
        page.evaluate("applyInput('a')")
        page.evaluate("applyInput('')")
    trace = page.evaluate("events")
    page.close()
    assert not errors, errors
    return trace


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser",required=True)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        result = {k:observe(browser, k=="trusted") for k in ("trusted","script")}
        path = OUT / f"capture-timing-{browser.version}.json"
        path.write_text(json.dumps(result,indent=2),encoding="utf-8")
        controls = {k:observe(browser, k=="trusted", render_log=False) for k in result}
        control_path = OUT / f"capture-unrendered-{browser.version}.json"
        control_path.write_text(json.dumps(controls,indent=2),encoding="utf-8")
        browser.close()
    scenario = json.loads(Path(__file__).with_name("modelinput.json").read_bytes())
    expected = [s["assertVisible"] for s in scenario if s.get("assertVisible","").startswith("Log")]
    check(controls, expected, control_path)
    check(result, expected, path)


def check(result, expected, path):
    for kind in ("script","trusted"):
        trace = result[kind]
        assert all(e["trusted"]==(kind=="trusted") for e in trace)
        for i, operation in enumerate(("insertText","deleteContentBackward")):
            batch = [e for e in trace if e["type"] == operation]
            print(kind,operation,[(e["at"],e["input"],e["model"]) for e in batch])
            assert len(batch)==4 and sum(e["at"]=="listener" for e in batch)==2, (kind,operation,path)
            assert "Log"+batch[-1]["log"] == expected[i], (kind,operation,path)


if __name__=="__main__":
    main()
