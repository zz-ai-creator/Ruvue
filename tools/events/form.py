"""Compare native form event order with HTML and Vue."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def record(browser, vue):
    page = browser.new_page()
    page.set_content("""<main id="app"><form>
        <input id="first" required><input id="last" required>
        <button id="send">Send</button><button id="alt">Other</button>
        <button id="resetter" type="reset">Reset</button>
    </form></main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
    page.evaluate("""vue=>{
        window.trace=[];
        const methods={
            invalid(e){trace.push("I"+e.target.id)},
            submit(e){trace.push("S"+e.submitter.id)},
            reset(){trace.push("R")},
            clicked(){trace.push("C")},
            unexpected(){trace.push("!")}
        };
        const listen=(el,type,fn,modifier="")=>{
            if(vue)el.setAttribute("v-on:"+type+modifier,fn);
            else el.addEventListener(type,e=>{
                if(modifier===".prevent")e.preventDefault();
                methods[fn](e);
            },modifier===".capture");
        };
        const form=document.querySelector("form");
        listen(form,"invalid","invalid",".capture");
        listen(form,"invalid","unexpected");
        listen(form,"submit","submit",".prevent");
        listen(form,"reset","reset",".prevent");
        listen(first,"invalid","clicked",".prevent");
        listen(send,"click","clicked");
        if(vue)Vue.createApp({methods}).mount("#app");
    }""",vue)
    page.click("#send")
    assert page.evaluate("document.activeElement.id")=="last"
    page.keyboard.type("Z")
    page.focus("#first")
    page.keyboard.type("A")
    page.keyboard.press("Enter")
    page.click("#alt")
    page.click("#resetter")
    assert page.input_value("#first")=="A"
    result=page.evaluate("trace")
    page.close()
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        traces = [record(browser, vue) for vue in (False, True)]
        (OUT/"form.json").write_text(json.dumps(traces))
        assert traces[0] == traces[1] == ["C","Ifirst","C","Ilast","C","Ssend","Salt","R"], traces
        print(browser.version, traces[0])
        browser.close()
