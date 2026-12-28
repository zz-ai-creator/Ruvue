"""Replay document listeners in Chrome (HTML and Vue) and both script engines."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from boundary import OUT, VUE, sync_playwright

HERE = Path(__file__).resolve().parent
FIXTURE = (HERE / "AdapterTargets.txt").read_text(encoding="utf8")
CASES = {
    "choices": [
        {"tree": True}, {"click": "Default"}, {"tree": True},
        {"click": "Read"}, {"tree": True}, {"focus": "Query"},
        {"type": "a"}, {"tree": True}, {"key": "Backspace"}, {"tree": True},
        {"type": "a"}, {"tree": True}, {"key": "Escape"}, {"tree": True},
    ],
    "replace": [
        step for action in [
            {"click": "Query"}, {"type": "a"}, {"key": "Control+a"},
            {"type": "a"}, {"key": "Enter"}, {"click": "Read"},
            {"click": "Query"}, {"type": "😀"}, {"key": "Backspace"},
            {"click": "Default"},
        ] for step in (action, {"tree": True})
    ],
}


def reference(browser, vue, steps):
    page = browser.new_page(offline=True)
    controls = FIXTURE.split("</button>", 1)[1].split("<text>", 1)[0]
    page.set_content("<main>" + controls + "</main>")
    if vue:
        page.add_script_tag(path=str(vue))
        assert page.evaluate("Vue.version") == "3.5.22"
        page.evaluate("""() => Vue.createApp({setup: () => ({
            enabled: Vue.ref(false), picked: Vue.ref(""), query: Vue.ref("")
        })}).mount("main")""")
    listener = FIXTURE.split("function install()", 1)[1].split("</script>", 1)[0]
    page.evaluate("""() => {
        const cap = {value:""}, bub = {value:""}
        window.trace = () => [cap.value, bub.value]
    """ + listener + "}")
    states = []
    for step in steps:
        action, value = next(iter(step.items()))
        if action == "tree":
            # Enter can queue a search event for the next frame.
            page.evaluate("()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r())))")
            states.append(page.evaluate("window.trace()"))
        elif action == "click":
            page.get_by_label(value, exact=True).click()
        elif action == "focus":
            page.get_by_label(value, exact=True).focus()
        elif action == "type":
            page.keyboard.insert_text(value)
        elif action == "key":
            page.keyboard.press(value)
        else:
            raise ValueError(action)
    page.close()
    assert all(states[-1])
    return states


def replay(args, path, scenario, engine, mixed, count):
    result = subprocess.run(
        [args.cli, "test", path, "--scenario", scenario, "--ruvis-path", args.renderer,
         "--json", "--engine", engine],
        env=dict(os.environ, RUVUE_DEV_HOST="off"), stdout=subprocess.PIPE, check=True,
    )
    record = json.loads(result.stdout)
    assert record["ok"] and record["engine"] == engine and record["requiresVm"]
    assert record["execution"] == ("rust-view" if mixed else "compiled")
    assert len(record["steps"]) == count and all(row["ok"] for row in record["steps"])
    states = []
    for row in record["steps"]:
        if row["action"] == "tree":
            labels = [n["label"] for n in row["elements"] if n.get("label")]
            pair = []
            for prefix in ("Capture ", "Bubble "):
                item, = [s for s in labels if s.startswith(prefix) and s.endswith("!")]
                pair.append(item[len(prefix):-1])
            states.append(pair)
    return states


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("renderer", type=Path)
    parser.add_argument("--browser", required=True)
    parser.add_argument("--vue", type=Path, default=VUE)
    parser.add_argument("--out", type=Path, default=OUT)
    args = parser.parse_args()
    if not __debug__:
        parser.error("Assertions required")
    args.out.mkdir(parents=True, exist_ok=True)
    refs = {}
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        print("Chrome", browser.version, flush=True)
        for case, steps in CASES.items():
            refs[case] = reference(browser, None, steps)
            assert reference(browser, args.vue, steps) == refs[case], case
        browser.close()
    with tempfile.TemporaryDirectory(dir=args.out) as folder:
        work = Path(folder).resolve()
        shutil.copyfile(HERE / "AdapterMarker.rv", work / "AdapterMarker.rv")
        for lang in ("js", "ts"):
            for mixed in (False, True):
                path = work / (("mixed" if mixed else "plain") + "-" + lang + ".rv")
                source = FIXTURE.replace("__LANG__", lang).replace(
                    "__IMPORT__", 'import AdapterMarker from "./AdapterMarker.rv"' if mixed else ""
                ).replace("__LEAF__", "<AdapterMarker/>" if mixed else "")
                path.write_text(source, encoding="utf8")
                for engine in ("quickjs", "v8"):
                    for case, steps in CASES.items():
                        scenario = work / (case + ".json")
                        scenario.write_text(json.dumps([{"click": "Listen"}, *steps]), encoding="utf8")
                        states = replay(args, path, scenario, engine, mixed, len(steps) + 1)
                        for index, (got, want) in enumerate(zip(states, refs[case], strict=True)):
                            assert got == want, (path.name, engine, case, index, got, want)
                        print(path.name, engine, case, len(states), flush=True)


if __name__ == "__main__":
    main()
