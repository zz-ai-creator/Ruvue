"""Compare native form event order with HTML and Vue."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def activation(browser, vue):
    page = browser.new_page()
    page.set_content("""<main id="app"><form>
      <input id="first" required><input id="last" required>
      <button id="send" type="submit">Send</button>
      <button id="stop" type="submit">Stop</button>
      <button id="resetter" type="reset">Reset</button>
    </form></main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
    page.evaluate("""vue=>{
        const form = document.querySelector("form");
        window.trace = [];
        const methods = {
            clicked(){trace.push("C")},
            submit(e){trace.push("S"+e.submitter.id)},
            reset(){trace.push("R")}
        };

        if(vue){
            methods.invalid=e=>trace.push("I"+e.target.id);
            form.setAttribute("v-on:invalid.capture","invalid");
            form.querySelector("#first").setAttribute("v-on:invalid.prevent","clicked");
        }else{
            form.addEventListener("invalid",e=>trace.push("I"+e.target.id),true);
            form.querySelector("#first").oninvalid=e=>{e.preventDefault();methods.clicked()};
        }
        for(const button of form.querySelectorAll("button")){
            const cancel = button.id==="stop";
            if(vue){
                button.setAttribute("v-on:keyup.a","$event.currentTarget.click()");
                button.setAttribute(cancel?"v-on:click.prevent":"v-on:click","clicked");
            }else{
                button.onkeyup=e=>{if(e.key==="a")e.currentTarget.click()};
                button.onclick=e=>{if(cancel)e.preventDefault();methods.clicked()};
            }
        }
        for(const kind of ["submit","reset"]){
            if(vue)form.setAttribute("v-on:"+kind+".prevent",kind);
            else form.addEventListener(kind,e=>{e.preventDefault();methods[kind](e)});
        }
        if(vue)Vue.createApp({methods}).mount("#app");
        document.querySelector("form").addEventListener("keyup",()=>trace.push("K"));
    }""", vue)
    page.locator("#send").press("a")
    assert page.evaluate("document.activeElement.id") == "last"
    page.fill("#last","B")
    page.fill("#first","A")
    for name in ("send", "stop", "resetter"):
        page.locator("#"+name).press("a")
    result = page.evaluate("trace")
    direct = page.evaluate("""()=>{
        window.trace=[];
        const first=document.querySelector("#first"),last=document.querySelector("#last");
        first.value=last.value="";
        document.querySelector("#send").click();
        trace.push("K");
        if(document.activeElement!==last)throw Error("Expected first uncanceled invalid control");
        first.value="A";last.value="B";
        for (const id of ["send","stop","resetter"]) {
            const button=document.getElementById(id);
            if(id==="resetter")button.dispatchEvent(new MouseEvent("click",{bubbles:true,cancelable:true}));
            else button.click();
            trace.push("K");
        }
        return trace;
    }""")
    assert direct == result, (direct, result)
    nonactivating = page.evaluate("""()=>{
        window.trace=[];
        document.getElementById("send").dispatchEvent(new WheelEvent("click"));
        document.getElementById("resetter").dispatchEvent(new DragEvent("click"));
        return trace;
    }""")
    assert nonactivating == ["C", "C"], (vue, nonactivating)
    page.close()
    return result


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


def owner(browser, vue):
    from pathlib import Path
    page = browser.new_page()
    template = Path(__file__).with_name("FormOwner.rv").read_text().split("<template>")[1].split("</template>")[0]
    page.set_content('<main id="app">'+template.replace('/>', '>')+'</main>')
    if vue:
        page.add_script_tag(path=str(VUE))
    page.evaluate("""vue=>{
        window.trace=[]
        const invalid=id=>trace.push("I"+id)
        const submit=id=>trace.push("S"+id)
        if(vue){
            Vue.createApp({data:()=>({first:"",last:"",log:""}),methods:{invalid,submit}}).mount("#app")
        }else{
            document.addEventListener("invalid",e=>invalid(e.target.id),true)
            document.addEventListener("submit",e=>{e.preventDefault(); submit(e.submitter.id)})
        }
    }""",vue)
    page.click("#save")
    assert page.evaluate("document.activeElement.id") == "first"
    page.get_by_text("Detached").click()
    page.click("#draft")
    page.click("#other-send")
    page.focus("#first")
    page.keyboard.type("A")
    page.keyboard.press("Enter")
    page.click("button[type=reset]")
    page.click("#save")
    result = page.evaluate("trace")
    page.close()
    return result


def mutate_entries(browser, vue):
    from pathlib import Path
    source = Path(__file__).with_name("FormMutate.browser.html").read_text()
    edit = source[source.index("function edit("):source.index("function read(")]
    page = browser.new_page()
    page.set_content("""<iframe name="sink"></iframe><main id="app">
      <div @formdata="read"><form action="about:blank" target="sink" @formdata="edit">
      <input name="item" value="A">
      <button name="action" value="save">Save</button>
      </form></div></main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
    page.evaluate("""vue=>{
        window.trace=[]
        """ + edit + """
        let previous=null
        const log={value:""}
        const read=e=>{
            if(previous!==e.formData) log.value+=" identity"
            trace.push(Array.from(e.formData))
            if(log.value)trace.push(log.value)
        }
        if(vue){
            Vue.createApp({methods:{read,edit}}).mount("#app")
        }else{
            document.querySelector("form").addEventListener("formdata",edit)
            document.querySelector("#app").addEventListener("formdata",read)
        }
    }""", vue)
    for _ in range(2):
        page.get_by_text("Save").click()
    result = page.evaluate("trace")
    page.close()
    return result


def entries(browser, vue):
    from pathlib import Path
    page = browser.new_page()
    html = Path(__file__).with_name("FormData.browser.html").read_text().split("<template>")[1].split("</template>")[0]
    # Submit into a local blank frame so the second click runs the real
    # construction algorithm without navigating away or sending data.
    html = html.replace("/>", ">").replace('<form id="main"', '<form action="about:blank" target="sink" id="main"')
    page.set_content('<iframe name="sink"></iframe><main id="app">'+html+'</main>')
    if vue:
        page.add_script_tag(path=str(VUE))
    page.evaluate("""vue=>{
        window.trace=[]
        const collect=e=>trace.push([e.bubbles,e.cancelable,Array.from(e.formData)])
        const cancel=()=>trace.push("C")
        if(vue){
            Vue.createApp({data:()=>({first:"A",second:"B",checked:true,off:false,choice:"b",log:""}),methods:{collect,cancel}}).mount("#app")
        }else{
            const fields=document.querySelectorAll("input")
            fields[0].value="A"
            fields[1].value=fields[2].value="B"
            fields[3].checked=true
            document.querySelector('[aria-label="Unnamed"]').checked=true
            document.querySelector("select").value="b"
            document.querySelector("form").addEventListener("submit",e=>{e.preventDefault();cancel()},{once:true})
            document.addEventListener("formdata",collect)
        }
    }""",vue)
    page.get_by_text("Save").click()
    assert page.evaluate("trace") == ["C"]
    page.get_by_text("Send").click()
    page.get_by_label("Enable").click()
    page.locator("select").press("Home")
    page.get_by_text("Save").click()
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
        clicks = [activation(browser, vue) for vue in (False, True)]
        assert clicks[0] == clicks[1] == ["C","Ifirst","C","Ilast","K","C", "Ssend", "K", "C", "K", "C", "R", "K"], clicks
        (OUT/"activation-form.json").write_text(json.dumps(clicks))
        print("activation", clicks)
        traces = [record(browser, vue) for vue in (False, True)]
        (OUT/"form.json").write_text(json.dumps(traces))
        assert traces[0] == traces[1] == ["C","Ifirst","C","Ilast","C","Ssend","Salt","R"], traces
        print(browser.version, traces[0])
        owners = [owner(browser, vue) for vue in (False, True)]
        (OUT/"form-owner.json").write_text(json.dumps(owners))
        print(owners)
        assert owners[0] == owners[1] == ["Ifirst","Sdraft","Sother-send","Ssave","Ifirst"]
        mutations = [mutate_entries(browser, vue) for vue in (False, True)]
        (OUT/"form-mutations.json").write_text(json.dumps(mutations))
        assert mutations[0] == mutations[1] == [[["item","C"],["action","save"],["item","D"]]] * 2, mutations
        data = [entries(browser, vue) for vue in (False, True)]
        (OUT/"form-data.json").write_text(json.dumps(data))
        print(data)
        assert data[0] == data[1] == ["C",
            [True,False,[["tag","A"],["tag","B"],["flag","on"],["choice","b"],["action","send"]]],
            [True,False,[["tag","A"],["tag","B"],["choice","a"],["action","save"]]]]
        browser.close()
