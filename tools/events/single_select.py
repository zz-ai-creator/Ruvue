"""Exercise HTML reset and Vue single-select writes including unchanged models."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def record(browser):
    page = browser.new_page()
    page.set_content("""<main id="app"><form>
        <select v-model="choice">
            <option value="a">Alpha</option>
            <option value="b" selected>Beta</option>
            <option value="c" disabled>Locked</option>
            <option value="d">Delta</option>
        </select>
        <button type="reset">Reset</button>
    </form><div>{{choice}}</div></main>""")
    page.add_script_tag(path=str(VUE))
    page.evaluate("""()=>{
        window.vm=Vue.createApp({data:()=>({choice:'a'})}).mount('#app')
        window.events=[]
        for(const kind of ['input','change']) {
            document.querySelector('select').addEventListener(kind,e=>{
                events.push([kind,e.target.value,vm.choice])
            })
        }
    }""")
    rows = []
    for action in [None, "Reset", "ArrowDown", "Reset", "ArrowDown", "Home"]:
        if action == "Reset":
            page.click("button")
        elif action:
            page.focus("select")
            page.keyboard.press(action)
        rows.append(page.evaluate("""()=>[
            document.querySelector('select').selectedOptions[0].label,
            vm.choice, events.splice(0)]"""))
    page.close()
    return rows


def capture(browser, parent):
    page = browser.new_page()
    listeners = ('@change.capture.stop.once="mark(\'P\',$event)" '
                 '@input="mark(\'I\',$event)" @change="mark(\'C\',$event)"')
    page.set_content(f"""<main id="app"><form {listeners if parent else ''}>
        <select v-model="choice" {'' if parent else listeners}>
            <option value="a">Alpha</option>
            <option value="b" selected>Beta</option>
            <option value="c" disabled>Locked</option>
            <option value="d">Delta</option>
        </select>
    </form><div>{{{{choice}}}}</div></main>""")
    page.add_script_tag(path=str(VUE))
    page.evaluate("""()=>{
        window.trace=[]
        window.vm=Vue.createApp({data:()=>({choice:'a'}),methods:{
            mark(k,e){trace.push(k+e.target.value+'/'+this.choice)}
        }}).mount('#app')
    }""")
    page.focus("select")
    rows = []
    for key in ["ArrowDown","ArrowDown","Home"]:
        page.keyboard.press(key)
        rows.append(page.evaluate("()=>[document.querySelector('select').value,vm.choice,trace.join(' ')]"))
    page.close()
    return rows


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        trace = record(browser)
        (OUT/"single-select.json").write_text(json.dumps(trace))
        print(browser.version, trace)
        captures = [capture(browser, parent) for parent in (False, True)]
        (OUT/"select-capture.json").write_text(json.dumps(captures))
        print(captures)
        browser.close()
        assert captures[0] == captures[1] == [
            ["b","a","Ib/a Pb/a"],
            ["d","d","Ib/a Pb/a Id/a Cd/d"],
            ["a","a","Ib/a Pb/a Id/a Cd/d Ia/d Ca/a"],
        ]
        assert trace == [
            ["Alpha","a",[]], ["Beta","a",[]],
            ["Delta","d",[["input","d","a"],["change","d","d"]]],
            ["Beta","d",[]],
            ["Delta","d",[["input","d","d"],["change","d","d"]]],
            ["Alpha","a",[["input","a","d"],["change","a","a"]]],
        ]
