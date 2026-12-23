"""Replay removal and stale references in Vue with trusted browser actions."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
here = Path(__file__).parent
source = (here / "DetachedFocusJS.rv").read_text(encoding="utf8")
setup = source.split('from "ruvue/host"', 1)[1].split("</script>", 1)[0]
template = source.split("<template>", 1)[1].split("</template>", 1)[0]
template = template.replace("<window ", "<div ").replace("</window>", "</div>")
steps = json.loads((here / "detachedfocus.json").read_bytes())

with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.set_content("<main></main>")
    page.add_script_tag(path=str(VUE))
    page.evaluate("""template => {
        const { ref } = Vue
        window.visited = []
        document.addEventListener("focusin", e => visited.push(e.target.id))
        Vue.createApp({template,setup(){
    """ + setup + """
            return {shown, log, visits, toggle, focused, probe}
        }}).mount("main")
    }""", template)
    for index, step in enumerate(steps, 1):
        name, value = next(iter(step.items()))
        if name == "key":
            page.keyboard.press(value)
        elif name == "assertFocused":
            active = page.evaluate("""() => document.activeElement === document.body
                ? null : document.activeElement.textContent""")
            assert active == value, (index, step, active)
        elif name in ("assertVisible", "assertHidden"):
            assert page.get_by_text(value, exact=True).is_visible() == (name == "assertVisible"), step
        elif name in ("click", "focus"):
            button = page.get_by_role("button", name=value, exact=True)
            getattr(button, name)()
        else:
            raise AssertionError(step)
    visits = page.evaluate("visited")
    assert visits.count("check") == 2, visits
    assert not errors, errors
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "detached-focus-vue.json").write_text(
        json.dumps({"browser": browser.version, "steps": len(steps), "focus": visits}), encoding="utf8")
    print(browser.version, len(steps), visits)
    browser.close()
