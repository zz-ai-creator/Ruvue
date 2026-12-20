"""Vue text bindings keep their model when HTML resets the controls."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def record(browser):
    page = browser.new_page()
    page.set_content("""<main id="app"><form @reset="log+=' R'" @reset.prevent.once="log+=' C'">
        <input v-model="x"><textarea v-model.lazy="y"></textarea>
        <button type="reset">Restore</button>
    </form><div>{{log}} {{x}}/{{y}}</div></main>""")
    page.add_script_tag(path=str(VUE))
    page.evaluate("""()=>{window.vm=Vue.createApp({
        data:()=>({x:'',y:'',log:''})
    }).mount('#app')}""")
    page.fill("input", "Ada")
    page.fill("textarea", "Hi")
    trace = []
    for _ in range(2):
        page.click("button")
        trace.append(page.evaluate("""()=>[vm.log,vm.x,vm.y,
            document.querySelector('input').value,document.querySelector('textarea').value]"""))
    page.type("input", "Z")
    page.type("textarea", "B")
    page.focus("input")
    trace.append(page.evaluate("()=>[vm.x,vm.y]"))
    page.close()
    return trace


def choices(browser):
    page = browser.new_page()
    page.set_content("""<main id="app"><form>
        <input type="checkbox" v-model="accepted">
        <input type="radio" name="pick" value="A" v-model="choice">
        <input type="radio" name="pick" value="B" v-model="choice">
        <select v-model="option"><option>A</option><option>B</option></select>
        <button type="reset">Reset</button>
    </form><div>{{accepted}} {{choice}} {{option}}</div></main>""")
    page.add_script_tag(path=str(VUE))
    page.evaluate("""()=>{window.vm=Vue.createApp({
        data:()=>({accepted:false,choice:'',option:'A'})
    }).mount('#app')}""")
    page.click("input[type=checkbox]")
    page.click("input[value=B]")
    page.select_option("select", "B")
    rows = []
    for selector in [None, "button", "input[type=checkbox]", "input[value=B]"]:
        if selector:
            page.click(selector)
        rows.append(page.evaluate("""()=>[
            ...Array.from(document.querySelectorAll('input'),i=>i.checked),
            document.querySelector('select').value,vm.accepted,vm.choice,vm.option]"""))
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
        (OUT/"reset.json").write_text(json.dumps(trace))
        print(browser.version, trace)
        assert trace == [[" R C","Ada","Hi","Ada","Hi"],
                         [" R C R","Ada","Hi","",""], ["Z","HiB"]]
        rows = choices(browser)
        (OUT/"reset-choice.json").write_text(json.dumps(rows))
        print(rows)
        assert rows == [
            [True, False, True, "B", True, "B", "B"],
            [False, False, False, "A", True, "B", "B"],
            [True, False, False, "A", True, "B", "B"],
            [True, False, True, "A", True, "B", "B"],
        ]
        browser.close()
