"""Check nesting, peer replacement, manual persistence and Escape order."""
from pathlib import Path
import json
import sys
from playwright.sync_api import sync_playwright
from native_hosts import NativeHosts

cli, ruvis, browser = (Path(arg).resolve() for arg in sys.argv[1:4])
out=Path(__file__).resolve().parents[2]/"target/css-popover-stack"
out.mkdir(parents=True,exist_ok=True)
markup="""<div>
<button popovertarget="p">Parent</button>
<button popovertarget="r">Peer</button>
<button popovertarget="m">Manual</button>
<section id="p" popover="auto"><button popovertarget="q">Child</button></section>
<section id="q" popover="auto"><button>Nested</button></section>
<section id="r" popover="auto"><button>Other</button></section>
<section id="m" popover="manual"><button>Persistent</button></section>
</div>"""
negative = "--negative" in sys.argv
if negative:
    markup = markup.replace('<button popovertarget="p">', '<button tabindex="-1" popovertarget="p">')
focus = "--focus" in sys.argv
manual_parent = "--manual-parent" in sys.argv
if manual_parent:
    markup = markup.replace('id="p" popover="auto"', 'id="p" popover="manual"')
if focus:
    markup = markup.replace("<button>Nested", "<button autofocus>Nested")
css="""body {margin:0}div {display:flex}
button {width:90px;height:32px}
section {width:100px;height:44px;margin:0;top:80px;left:0;padding:0;border:0}
#q {left:110px} #r {left:220px} #m {left:330px}"""
if "--attributes" in sys.argv:
    css = """body {margin:0}div {display:flex}
button {width:90px;height:32px}
section {width:100px;height:44px;margin:0;top:80px;left:0;padding:0;border:0}
[id=q] {left:110px} [id=r] {left:220px} [id=m] {left:330px}"""
(out/"App.rv").write_text('<template><window width="480px" height="320px">'+markup+'</window></template><script lang="rust">struct State {count:i32} fn init()->State {State{count:0}} impl State {}</script><style>'+css+'</style>',encoding="utf8")
steps=[]
with sync_playwright() as pw:
    app=pw.chromium.launch(executable_path=browser)
    page=app.new_page(viewport={"width":480,"height":320})
    page.set_content("<!doctype html><style>"+css+"</style>"+markup)
    for action, expected in [("Manual","m"),("Parent","pm"),("Child","pqm"),("Escape","pm"),
                             ("Child","pqm"),("Peer","rm"),("Escape","m"),("Manual","")]:
        if negative or manual_parent and action=="Peer":
            break
        if action=="Escape":
            page.keyboard.press(action)
            steps.append({"key":action})
        else:
            page.get_by_text(action,exact=True).click()
            steps.append({"click":action})
        actual=page.evaluate("Array.from(document.querySelectorAll(':popover-open'), el=>el.id).join('')")
        assert actual==expected,(action,actual,expected)
        if focus and action=="Child":
            assert page.evaluate("document.activeElement.textContent")=="Nested"
            steps.append({"assertFocused":"Nested"})
        if focus and action=="Escape" and expected=="pm":
            page.evaluate("new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)))")
            if manual_parent:
                assert page.evaluate("document.activeElement.textContent")=="Child"
                steps.append({"assertFocused":"Child"})
            else:
                assert page.evaluate("document.activeElement === document.body")
                steps.append({"assertFocused":None})
        for key,label in zip("pqrm",["Child","Nested","Other","Persistent"]):
            steps.append({"assertVisible" if key in actual else "assertHidden":label})
    if negative:
        page.mouse.click(30,15)
        steps.extend([{"pointerDown":[30,15]}, {"pointerUp":[30,15]}, {"assertFocused":"Parent"}])
        for key,label in [("Tab","Child"), ("Tab","Peer"), ("Shift+Tab","Child")]:
            page.keyboard.press(key)
            assert page.evaluate("document.activeElement.textContent")==label
            steps.extend([{"key":key},{"assertFocused":label}])
    elif not focus and not manual_parent:
        for key, label in [("Shift+Tab","Peer"),("Shift+Tab","Parent"),("Enter","Parent"),
                           ("Tab","Child"),("Enter","Child"),("Tab","Nested"),("Tab","Peer"),
                           ("Shift+Tab","Nested"),("Shift+Tab","Child"),("Shift+Tab","Parent")]:
            page.keyboard.press(key)
            actual=page.evaluate("document.activeElement.textContent")
            assert actual==label,(key,label,actual)
            steps.extend([{"key":key},{"assertFocused":label}])
    app.close()
(out/"steps.json").write_text(json.dumps(steps),encoding="utf8")
hosts=NativeHosts()
for mode in ("required","off"):
    result=hosts.run(cli,out,mode,*([] if sys.argv[2] == "crates.io" else ["--ruvis-path",str(ruvis)]))
    if result.returncode:
        raise RuntimeError((result.stdout+result.stderr)[:1600])
    print(mode,"Chrome popover stack matched")
