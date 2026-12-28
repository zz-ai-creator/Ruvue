"""Compare borrowed event getters with the browser in an isolated offline page."""
import argparse
import hashlib
import json
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[2]
# Pin each interface independently of the implementation under test.
# isTrusted is an own attribute and has a separate dispatch check.
FIELDS = {
    "AnimationEvent": "animationName elapsedTime pseudoElement".split(),
    "ClipboardEvent": "clipboardData".split(),
    "CompositionEvent": "data".split(),
    "CustomEvent": "detail".split(),
    "DragEvent": "dataTransfer".split(),
    "Event": "type bubbles cancelable composed target currentTarget eventPhase timeStamp defaultPrevented".split(),
    "FocusEvent": "relatedTarget".split(),
    "FormDataEvent": "formData".split(),
    "InputEvent": "data inputType isComposing dataTransfer".split(),
    "KeyboardEvent": "ctrlKey shiftKey altKey metaKey key code location repeat isComposing".split(),
    "MediaQueryListEvent": "matches media".split(),
    "MouseEvent": "ctrlKey shiftKey altKey metaKey clientX clientY screenX screenY button buttons relatedTarget movementX movementY".split(),
    "PointerEvent": "pointerId width height pressure pointerType isPrimary".split(),
    "SubmitEvent": "submitter".split(),
    "ToggleEvent": "oldState newState source".split(),
    "TouchEvent": "ctrlKey shiftKey altKey metaKey touches targetTouches changedTouches".split(),
    "TransitionEvent": "propertyName elapsedTime pseudoElement".split(),
    "UIEvent": "view detail".split(),
    "WheelEvent": "deltaX deltaY deltaZ deltaMode".split(),
}

PROBE = """(api,fields,custom) => {
 const result={}
 const form=custom?custom.brand({},'FormData'):new FormData()
 const samples=Object.fromEntries(Object.keys(fields).map(k=>[k,new api[k]('trial',k==='FormDataEvent'?{formData:form}:{})]))
 samples.plain={}
 samples.forged=Object.create(api.KeyboardEvent.prototype)
 samples.wrong=Object.setPrototypeOf(new api.Event('not-key'),api.KeyboardEvent.prototype)
 samples.derived=new (class extends api.KeyboardEvent{})('synthetic',{key:'Z'})
 samples.changed=Object.setPrototypeOf(new api.KeyboardEvent('keydown',{key:'F'}),null)
 for(const [name,keys] of Object.entries(fields)){
   for(const key of keys) {
     const getter=Object.getOwnPropertyDescriptor(api[name].prototype,key)?.get
     for(const [id,obj] of Object.entries(samples)){
       const label=[name,key,id].join('/')
       if (!getter){result[label]='absent';continue}
       try {
         const value=getter.call(obj)
         result[label]=key==='timeStamp'?typeof value:value===form?'form':typeof value+':'+String(value)
       } catch(e){result[label]='throws '+e.name}
     }
   }
 }
 return result
}"""

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--browser", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    source = ROOT / "crates/ruvue-compiler/src/event.js"
    code = source.read_bytes()
    manifest = json.loads((ROOT / "docs/reference/capabilities.json").read_bytes())
    names = manifest["scriptHost"]["scriptDispatch"]["defaultViewConstructors"]
    if sorted(FIELDS) != sorted(names):
        raise AssertionError("Event constructor list changed. Review the expected fields.")
    # These accessors use only the clock host call. No device or VM is simulated.
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=str(args.browser))
        page = browser.new_page(offline=True)
        result = page.evaluate("""() => {
          const __rvHost = name => {
            if (name !== "now") throw Error("Unexpected host call " + name);
            return "1";
          };
          """ + code.decode("utf8") + """
          const run = """ + PROBE + """;
          const api = __rvEventCore.interfaces;
          const fields = {};
          for (const [name, ctor] of Object.entries(api)) {
            // Touch and TouchList are contact data, not dispatchable Event interfaces.
            if (ctor !== api.Event && !(ctor.prototype instanceof api.Event)) continue;
            fields[name] = Object.entries(Object.getOwnPropertyDescriptors(ctor.prototype))
              .filter(([, descriptor]) => descriptor.get).map(([key]) => key);
          }
          return {fields, web:run(window, fields, null), actual:run(api, fields, __rvEventCore)};
        }""")
        result["version"] = browser.version
        browser.close()
    result["source"] = hashlib.sha256(code).hexdigest()
    diff = {key: [value, result["actual"].get(key)]
            for key, value in result["web"].items() if value != result["actual"].get(key)}
    result["diff"] = diff
    with args.out.open("x", encoding="utf8") as stream:
        json.dump(result, stream, indent=2)
    if result["fields"] != FIELDS:
        raise AssertionError("Unexpected prototype getter set or ordering")
    total = sum(map(len, FIELDS.values())) * (len(FIELDS) + 5)
    if len(result["web"]) != total or "absent" in result["web"].values():
        raise AssertionError("Browser did not expose every getter")
    if diff or result["web"].keys() != result["actual"].keys():
        raise AssertionError(f"Getter receiver mismatches: {len(diff)}")
    print(result["version"], len(FIELDS), total)


if __name__ == "__main__":
    main()
