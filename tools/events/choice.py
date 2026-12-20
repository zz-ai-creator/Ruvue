"""Compare checkbox preactivation, rollback and input/change in HTML and Vue."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def record(browser, vue):
    page = browser.new_page()
    page.set_content('<main id="app"><input type="checkbox" id="box"></main>')
    if vue:
        page.add_script_tag(path=str(VUE))
        assert page.evaluate("Vue.version") == "3.5.22"
    page.evaluate("""vue=>{
        window.trace=[];
        window.models=[];
        const read=e=>trace.push([e.type,e.target.checked,e.target.indeterminate]);
        if(vue){
            for(const type of ['click','input','change'])box.setAttribute('v-on:'+type,'read');
            box.setAttribute('v-on:click.prevent.once','cancel');
            box.setAttribute('v-model','flag');
            Vue.createApp({
                data(){return {flag:false}},
                methods:{
                    read(e){read(e);models.push([e.type,e.target.checked,this.flag])},
                    cancel(){}
                }
            }).mount('#app');
        }else{
            for(const type of ['click','input','change'])box.addEventListener(type,read);
            box.addEventListener('click',e=>e.preventDefault(),{once:true});
        }
        box.indeterminate=true;
    }""", vue)
    for _ in range(3):
        page.click("#box")
        page.evaluate("trace.push(['after',box.checked,box.indeterminate])")
    result = page.evaluate("trace")
    if vue:
        models = page.evaluate("models")
        (OUT / "choice-model.json").write_text(json.dumps(models))
        assert models == [
            ["click", True, False], ["click", True, False],
            ["input", True, False], ["change", True, True],
            ["click", False, True], ["input", False, True], ["change", False, False],
        ], models
    page.close()
    return result


def radio(browser, vue):
    page = browser.new_page()
    page.set_content('<main id="app"><input type="radio" name="pick" value="A">'
                     '<input type="radio" name="pick" value="B"></main>')
    if vue:
        page.add_script_tag(path=str(VUE))
    page.evaluate("""vue=>{
        window.trace=[];
        const read=e=>trace.push([e.type,e.target.value,e.target.checked]);
        for (const box of document.querySelectorAll("input")) {
            for (const type of ["click","input","change"]) {
                if(vue) box.setAttribute("v-on:"+type,"read");
                else box.addEventListener(type,read);
            }
            if(vue) box.setAttribute("v-model","picked");
            if(box.value==="B"){
                if(vue) box.setAttribute("v-on:click.prevent.once","cancel");
                else box.addEventListener("click",e=>e.preventDefault(),{once:true});
            }
        }
        if(vue) Vue.createApp({data(){return {picked:""}},methods:{read,cancel(){}}}).mount("#app");
    }""", vue)
    for key in "ABABB":
        page.click(f"input[value={key}]")
        page.evaluate("trace.push(['after',document.querySelector('input:checked').value])")
    page.keyboard.press("ArrowLeft")
    page.evaluate("trace.push(['focus',document.activeElement.value])")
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
        traces = [record(browser, vue) for vue in [False, True]]
        (OUT / "choice.json").write_text(json.dumps(traces))
        expected = [["click", True, False], ["after", False, True]]
        for checked in (True, False):
            expected.extend([[kind, checked, False] for kind in ("click", "input", "change", "after")])
        assert traces[0] == traces[1] == expected, traces
        print(browser.version, traces[0])
        radios = [radio(browser, vue) for vue in (False, True)]
        (OUT / "radio.json").write_text(json.dumps(radios))
        expected = []
        for i, key in enumerate("ABABB"):
            expected.append(["click", key, True])
            if i in (0, 3):
                expected.extend([[kind, key, True] for kind in ("input", "change")])
            expected.append(["after", "A" if i < 3 else "B"])
        expected.extend([[kind, "A", True] for kind in ("click", "input", "change")])
        expected.append(["focus", "A"])
        assert radios[0] == radios[1] == expected, radios
        print(browser.version, radios[0])
        browser.close()
