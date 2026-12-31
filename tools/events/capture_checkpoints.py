"""Compare Vue update checkpoints during keyboard and synchronous input dispatch."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright


def sample(browser, keyboard, *, render_log=True):
    source = Path(__file__).with_name("ReactiveCapture.browser.html").read_text(encoding="utf8")
    script = source.split("</script>")[0].split(">", 1)[1]
    template = source.split("<template>")[1].split("</template>")[0]
    if not render_log:
        # Keep the ref write, remove only the template's dependency on it.
        assert template.count("{{ log }}") == 1
        template = template.replace("{{ log }}", "")
    page = browser.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.set_content("<main></main>")
    page.add_script_tag(path=str(VUE))
    page.evaluate(r"""([script, template])=>{
        window.trace = []
        const init = new Function("const {ref}=Vue;" + script + "\nreturn {title,log,see}")
        Vue.createApp({template, setup(){
            const model = init()
            const record = phase => trace.push([phase, document.querySelector("input").value, model.title.value])
            Vue.onUpdated(()=>record("updated"))
            return {...model, see(event){
                record(trace.length ? "second" : "first")
                model.see(event)
                queueMicrotask(()=>record("checkpoint"))
            }}
        }}).mount("main")
    }""", [script, template])
    field = page.get_by_label("Title")
    field.focus()
    if keyboard:
        page.keyboard.type("a")
    else:
        field.evaluate("""el=>{
            el.value="a"
            el.dispatchEvent(new InputEvent("input",{data:"a",inputType:"insertText",bubbles:true}))
        }""")
    result = page.evaluate("async ()=>{await Vue.nextTick(); return {version:Vue.version, trace}}")
    page.close()
    assert not errors, errors
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        report = {"browser":browser.version, "keyboard":sample(browser, True),
                  "synchronous":sample(browser, False)}
        report["keyboard_unrendered"] = sample(browser, True, render_log=False)
        report["synchronous_unrendered"] = sample(browser, False, render_log=False)
        browser.close()
    OUT.mkdir(exist_ok=True, parents=True)
    (OUT / "capture-checkpoints.json").write_text(json.dumps(report, indent=2), encoding="utf8")
    print(report)
    # This is a paired diagnostic. Keep the separate real-keyboard parity
    # assertion in component_emit.py even when Vue patches between callbacks.
    for mode in ("keyboard", "synchronous"):
        rows = [row for row in report[mode]["trace"] if row[0] in ("first", "second")]
        assert len(rows) == 2 and rows[0] == ["first", "a", ""], report
    assert report["synchronous"]["trace"][:2] == [
        ["first", "a", ""], ["second", "a", "a"]
    ], report

    for mode in ("keyboard_unrendered", "synchronous_unrendered"):
        trace = report[mode]["trace"]
        listeners = [row for row in trace if row[0] in ("first", "second")]
        assert listeners == [["first", "a", ""], ["second", "a", "a"]], report
        callback = trace.index(listeners[1])
        checkpoint = next(i for i, row in enumerate(trace) if row[0] == "checkpoint")
        assert (checkpoint < callback) == (mode == "keyboard_unrendered"), report
