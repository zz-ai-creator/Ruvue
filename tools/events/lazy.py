"""Verify Vue 3 lazy editor ordering, including listener declaration order."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def record(browser):
    page = browser.new_page()
    page.set_content("""<main id="app">
      <input id="entry" @input="observe" @change.capture="capture" @change="commit"
        v-model.lazy="title" @keydown.escape="log+=' K'">
      <textarea id="notes" v-model.lazy="notes"></textarea>
      <button @click="title='Set'">Replace</button>
      <output>{{ title }}</output>
    </main>""")
    page.add_script_tag(path=str(VUE))
    page.evaluate("""()=>{
        window.trace=[];
        window.vm=Vue.createApp({
            data(){return {title:"",notes:"",log:""}},
            methods:{
                observe(e){trace.push(["input",e.target.value,this.title])},
                capture(e){trace.push(["capture",e.target.value,this.title])},
                commit(e){trace.push(["change",e.target.value,this.title])}
            }
        }).mount("#app");
    }""")
    page.focus("#entry")
    page.keyboard.type("Ada")
    page.keyboard.press("Escape")
    assert page.evaluate("[entry.value,vm.title,vm.log]") == ["Ada",""," K"]
    page.keyboard.press("Enter")
    page.keyboard.type("X")
    page.focus("#notes")
    page.keyboard.type("A")
    page.keyboard.press("Enter")
    page.keyboard.type("B")
    assert page.evaluate("vm.notes") == ""
    page.click("button")
    assert page.evaluate("[entry.value,vm.title,vm.notes]") == ["Set","Set","A\nB"]
    result = page.evaluate("trace")
    page.close()
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        result = record(browser)
        (OUT/"lazy.json").write_text(json.dumps(result))
        expected = [["input", v, ""] for v in ("A", "Ad", "Ada")]
        expected.extend([["capture","Ada",""],["change","Ada","Ada"],
                         ["input","AdaX","Ada"],["capture","AdaX","Ada"],
                         ["change","AdaX","AdaX"]])
        assert result == expected, result
        print(browser.version, result)
        browser.close()
