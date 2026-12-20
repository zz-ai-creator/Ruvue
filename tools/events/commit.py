"""Check text commitment and blur order against HTML and Vue."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def record(browser, vue):
    page = browser.new_page()
    page.set_content("""<main id="app">
      <input id="title"><input id="other">
      <button id="replace">Replace</button><textarea id="notes"></textarea>
    </main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
    page.evaluate("""vue => {
        window.trace=[];
        const handlers={
            commit(e){trace.push("C"+e.target.value)},
            leave(){trace.push("B")},
            block(){trace.push("K")},
            replace(){document.querySelector("#title").value="Set"}
        };
        for(const input of document.querySelectorAll("input,textarea")){
            if(vue){
                input.setAttribute("v-on:change","commit");
                input.setAttribute("v-on:blur","leave");
            }else{
                input.addEventListener("change",handlers.commit);
                input.addEventListener("blur",handlers.leave);
            }
        }
        if(vue){
            other.setAttribute("v-on:keydown.enter.prevent","block");
            replace.setAttribute("v-on:click","replace");
            Vue.createApp({methods:handlers}).mount("#app");
        }else{
            other.addEventListener("keydown",e=>{
                if(e.key==="Enter"){e.preventDefault();handlers.block()}
            });
            replace.addEventListener("click",handlers.replace);
        }
    }""", vue)
    page.focus("#title")
    page.keyboard.type("Ada")
    page.keyboard.press("Enter")
    page.keyboard.press("Enter")
    page.focus("#other")
    page.keyboard.type("Q")
    page.keyboard.press("Enter")
    page.focus("#title")
    page.click("#replace")
    page.focus("#title")
    page.focus("#other")
    page.keyboard.press("End")
    page.keyboard.type("X")
    page.keyboard.press("Backspace")
    page.focus("#notes")
    page.keyboard.type("a")
    page.keyboard.press("Enter")
    page.keyboard.type("b")
    assert page.evaluate("trace") == ["CAda","B","K","CQ","B","B","B","B"]
    page.focus("#title")
    trace = page.evaluate("trace")
    page.close()
    return trace


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        traces = [record(browser, vue) for vue in (False, True)]
        (OUT/"commit.json").write_text(json.dumps(traces))
        assert traces[0] == traces[1] == ["CAda","B","K","CQ","B","B","B","B","Ca\nb","B"], traces
        print(browser.version, traces[0])
        browser.close()
