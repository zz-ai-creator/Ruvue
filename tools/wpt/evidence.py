"""File-level traceability. A linked case does not imply complete API support."""
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
LOCAL = {
    "interaction.js": """Document.getElementById Document.activeElement Element.focus Element.blur
        Element.setSelectionRange Element.selectionStart Element.selectionEnd Element.selectionDirection
        Element.getBoundingClientRect Element.isConnected Document.querySelector Element.querySelector
        Element.contains Element.closest Element.matches Element.addEventListener Element.removeEventListener
        Element.dispatchEvent AbortController.abort IntersectionObserver IntersectionObserver.takeRecords
        Element.scrollBy Element.scrollTo Element.scrollTop Element.scrollHeight Element.offsetHeight""".split(),
    "globals.js": ["Window.addEventListener", "Window.dispatchEvent", "DOMException", "DOMException.code",
                   "DOMException.name", "DOMException.message", "AbortSignal.any", "AbortSignal.throwIfAborted"],
    "image-data.js": ["CanvasRenderingContext2D." + n for n in ("createImageData","putImageData","getImageData")],
    "canvas-batch.js": ["CanvasRenderingContext2D.getImageData"],
}
# Event and EventTarget belong to the dispatch declarations, outside the mounted index.
DISPATCH = {"Event", "EventTarget", "Event.srcElement"}


def assess(report, files, inventory, differences):
    engine = report["engine"]
    links = {key: {"upstream": [], "local": []} for key in inventory}
    external = {}
    known, unexpected = [], []
    by_path = {f["path"]: f for f in files}
    debt = {}
    for item in differences:
        path = item["path"]
        if (path in debt or path != "dom/abort/event.any.js" or not item["reason"]
                or not item["owner"] or set(item["expected"]) != {"v8", "quickjs"}):
            raise ValueError("Unreviewed difference " + path)
        debt[path] = item
    for path, item in by_path.items():
        if item["mode"] == "blocked" and not item.get("reason"):
            raise ValueError("Missing blocker reason " + path)
        if "tests" in item and not item.get("apis"):
            raise ValueError("Unmapped WPT " + path)
        for key in item.get("apis", []):
            if key not in inventory and key not in DISPATCH:
                raise ValueError("Unknown API " + key)
    passed = total = local = 0
    for path, result in report["results"].items():
        upstream = path in by_path
        tests = result.get("tests", [])
        if upstream:
            entry = by_path[path]
            total += len(tests)
            passed += sum(t[0] == 0 for t in tests)
            names = json.dumps(sorted(t[1] for t in tests)).encode()
            if hashlib.sha256(names).hexdigest() != entry["namesSha256"]:
                unexpected.append(path)
            observed = {name: msg for status,name,msg in tests if status == 1}
            expected = debt[path]["expected"][engine] if path in debt else {}
            if (observed != expected or sum(t[0] != 0 for t in tests) != len(expected)
                    or result.get("status") != 0 or len(tests) != entry["tests"]):
                unexpected.append(path)
            elif expected:
                known.append(dict(path=path, reason=debt[path]["reason"], owner=debt[path]["owner"],
                                  failures=observed))
            keys = entry["apis"]
        else:
            if path != "timeout":
                local += sum(t[0] == 0 for t in tests)
            keys = LOCAL.get(path, [])
        for key in keys:
            if key in DISPATCH:
                external.setdefault(key, []).append(path)
            else:
                links[key]["upstream" if upstream else "local"].append(path)
    report["coverage"] = dict(upstreamPassed=passed, upstreamTotal=total, localPassed=local,
        contracts=len(links), mapped=sum(any(x.values()) for x in links.values()), links=links,
        dispatch=external, unmappedInRun=[k for k,v in links.items() if not any(v.values())])
    report["knownDifferences"] = known
    report["blockers"] = {k:v["reason"] for k,v in by_path.items() if v["mode"] == "blocked"}
    return sorted(set(unexpected))
