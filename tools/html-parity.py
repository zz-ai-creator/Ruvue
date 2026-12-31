"""Strict Chrome comparison for native HTML layout, accessibility and interaction.

Each fixture uses identical author CSS at both ends. A browser-only run captures
a stable reference without launching a native executable. Failed runs preserve
all reference frames, difference images, native responses and scenario steps.
"""

import argparse
import hashlib
from functools import lru_cache
import importlib.util
import json
from pathlib import Path
import re
import shutil
import subprocess
import time
import xml.etree.ElementTree as ET

from playwright.sync_api import sync_playwright


HERE = Path(__file__).resolve().parent
SOURCE = HERE / "fixtures" / "html-parity"
spec = importlib.util.spec_from_file_location("raster_parity", HERE / "raster-parity.py")
raster = importlib.util.module_from_spec(spec)
spec.loader.exec_module(raster)

ROLES = {
    "heading": "Heading", "separator": "Separator", "link": "Link",
    "checkbox": "Checkbox", "radio": "Radio", "textbox": "TextInput",
    "combobox": "Select", "progressbar": "ProgressBar", "form": "Form", "button": "Button",
}
CASES = ("Inline", "Headings", "Link", "Resize", "Checked", "Defaults", "Password", "Choices", "Form")
OUTPUTS = {"Link": ["target"], "Choices": ["choice"], "Form": ["submits", "resets"]}


@lru_cache(maxsize=32)
def host_digest(path, identity):
    """Rehash a regenerated host even if its cache filename is unchanged."""
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def save(path, value):
    path.write_text(json.dumps(value, indent=2), encoding="utf-8")


def browser_source(case):
    # Only fixture syntax is translated. Event handlers depend on the browser's
    # native activation, group selection, validation, submit and reset behavior.
    source = case.read_text(encoding="utf8")
    _, html = source.split("<template>", 1)
    # Independent HTML initial state, never derived from the emitted native tree.
    models = {'Checked': {'visible': False, 'locked': True, 'size': 'small'}, 'Choices': {'format': 'plain'}, 'Form': {'title': '', 'submits': 0, 'resets': 0}, 'Link': {'count': 0}, 'Password': {'secret': 'Marker71'}, 'Resize': {'both': '', 'fixed': '', 'horizontal': '', 'vertical': ''}}.get(case.stem, {})
    xml = "<template>" + html.replace("<style scoped>", "<style>")
    xml = re.sub(r' (disabled|required)(?=[\s/>])', r' \1=""', xml)
    xml = xml.replace('@click=', 'data-click=').replace('@submit.prevent=', 'data-submit=')
    xml = xml.replace('@reset=', 'data-reset=')
    root = ET.fromstring("<root>" + xml + "</root>")
    window = root.find("template/window")
    viewport = {k: int(window.attrib.pop(k).removesuffix("px")) for k in ("width", "height")}
    window.tag = "main"
    for element in window.iter():
        model = element.attrib.pop("v-model", None)
        if model:
            value = models[model]
            if element.tag == "select":
                for option in element.findall("option"):
                    if option.get("value") == value:
                        option.set("selected", "")
            elif element.tag == "textarea":
                element.text = value
            elif element.get("type") == "checkbox":
                if value:
                    element.set("checked", "")
            elif element.get("type") == "radio":
                if element.get("value") == value:
                    element.set("checked", "")
            else:
                element.set("value", value)
        if element.text:
            element.text = re.sub(r"{{\s*(\w+)\s*}}", lambda m: str(models[m[1]]), element.text)
    reset = "*{box-sizing:border-box}body{margin:0}main{width:100vw;height:100vh}"
    markup = ET.tostring(window, method="html", encoding="unicode")
    return viewport, f"<!doctype html><style>{reset}{root.find('style').text}</style>{markup}"


SETUP = """() => {
    const byId = id => document.getElementById(id);
    const bump = id => {
        const node = byId(id);
        node.textContent = node.textContent.replace(/[0-9]+$/, n => Number(n) + 1);
    };
    byId("jump")?.addEventListener("click", e => { e.preventDefault(); bump("target"); });
    byId("format")?.addEventListener("change", e => byId("choice").textContent = e.target.value);
    byId("details")?.addEventListener("submit", e => { e.preventDefault(); bump("submits"); });
    byId("details")?.addEventListener("reset", () => bump("resets"));
}"""


def nodes(page):
    boxes = page.locator("[id]").evaluate_all("""nodes => nodes.map(n => {
        const {x, y, width, height} = n.getBoundingClientRect();
        return {elementId:n.id, type:n.localName, layoutBounds:{x, y, width, height}};
    })""")
    if not boxes or len(set(b["elementId"] for b in boxes)) != len(boxes):
        raise ValueError("Every testable node needs a unique ID")
    session = page.context.new_cdp_session(page)
    tree = session.send("DOM.getDocument")["root"]["nodeId"]
    raw = {}
    for box in boxes:
        ident = box["elementId"]
        if box["type"] in ("div", "p"):
            continue
        node = session.send("DOM.querySelector", {"nodeId": tree, "selector": "#" + ident})
        ax = session.send("Accessibility.getPartialAXTree", {
            "nodeId": node["nodeId"], "fetchRelatives": False,
        })["nodes"][0]
        raw[ident] = ax
        props = {p["name"]: p["value"].get("value") for p in ax.get("properties", [])}
        role = ROLES[ax["role"]["value"]]
        box["role"] = role
        if ax.get("name", {}).get("value"):
            box["label"] = ax["name"]["value"]
        if role in ("Button", "Radio", "Checkbox", "TextInput", "Select"):
            box["disabled"] = props.get("disabled", False)
        if role == "TextInput":
            box["multiline"] = props["multiline"]
            box["required"] = props.get("required", False)
            box["password"] = page.locator("#" + ident).evaluate("n => n.type === 'password'")
            if box["password"]:
                box["text"] = ax["value"]["value"]
                if set(box["text"]) != {"•"}:
                    raise ValueError("Browser exposed an unmasked password value")
        if role == "Heading":
            box["level"] = props["level"]
        if role in ("Checkbox", "Radio"):
            box["checked"] = props["checked"] == "true"
        if role == "ProgressBar":
            box.update(valueMin=props["valuemin"], valueMax=props["valuemax"], valueNow=ax["value"]["value"])
    session.detach()
    return boxes, raw


def center(box):
    return [box["x"] + box["width"] / 2, box["y"] + box["height"] / 2]


def interact(case, page, boxes):
    # Native and reference replays share the actual pointer coordinates and
    # key edges. Intermediate actions never use a native result as an oracle.
    def rect(ident):
        return page.locator("#" + ident).bounding_box()

    def pointer(ident):
        point = center(rect(ident))
        return [{"pointerDown": point}, {"pointerUp": point}]

    if case == "Resize":
        for box in boxes:
            r = rect(box["elementId"])
            x = r["x"] + r["width"] - 4
            y = r["y"] + r["height"] - 4
            yield [{"drag": [[x, y], [x + 12, y + 6], [x + 24, y + 12]]}]
    elif case in ("Checked", "Defaults"):
        for key in ("Tab", "Space", "Enter", "Tab", "ArrowRight", "ArrowLeft"):
            yield [{"key": key}]
        for ident in ("flag", "large"):
            yield pointer(ident)
    elif case == "Choices":
        for key in ("Tab", "ArrowDown", "ArrowDown", "ArrowUp", "Home", "End",
                    "Home", "Space", "ArrowDown", "Escape", "Space", "ArrowDown", "Enter"):
            yield [{"key": key}]
    elif case == "Form":
        yield [{"key": "Tab"}]
        yield [{"key": "Enter"}]
        yield [{"type": "Draft"}]
        yield [{"key": "Enter"}]
        yield pointer("submit")
        yield pointer("reset")
        yield pointer("submit")
    elif case == "Link":
        for key in ("Tab", "Space", "Enter"):
            yield [{"key": key}]
        yield pointer("jump")
    elif case == "Password":
        yield [{"key": "Tab"}]
        yield [{"key": "End"}, {"type": "xy"}]
        yield [{"key": "Backspace"}]
        yield [{"key": "Control+a"}]
        yield [{"key": "Control+c"}]
        yield [{"key": "Control+x"}]


def replay(page, batch):
    for step in batch:
        op, arg = next(iter(step.items()))
        if op == "drag":
            page.mouse.move(*arg[0])
            page.mouse.down()
            for point in arg[1:]:
                page.mouse.move(*point)
            page.mouse.up()
        elif op in ("pointerDown", "pointerUp"):
            page.mouse.move(*arg)
            (page.mouse.down if op == "pointerDown" else page.mouse.up)()
        elif op == "type":
            page.keyboard.insert_text(arg)
        elif op == "key":
            page.keyboard.press(arg)
        else:
            raise ValueError(op)
    page.evaluate("() => new Promise(resolve => requestAnimationFrame(() => resolve(true)))")


def capture(browser, case, scale, folder):
    viewport, markup = browser_source(case)
    page = browser.new_page(viewport=viewport, device_scale_factor=scale, color_scheme="light")
    try:
        page.set_content(markup)
        page.evaluate(SETUP)
        raster.css.reference(page, folder.with_suffix(".png"))
        boxes, raw = nodes(page)
        save(folder / "accessibility.json", raw)
        ranges = page.locator("span, p, a").evaluate_all("""nodes => nodes.map(n => {
            const range = document.createRange();
            range.selectNodeContents(n);
            return [n.outerHTML, [...range.getClientRects()].map(r=>r.toJSON())];
        })""")
        trace = []
        for batch in interact(case.stem, page, boxes):
            replay(page, batch)
            state = page.evaluate("""outputs => ({
                focused: document.activeElement.id || null,
                text: outputs.map(id => document.getElementById(id).textContent),
                controls: Object.fromEntries([...document.querySelectorAll('button,input,textarea,select,a')]
                    .map(n => {
                        const value = {};
                        if (n.type === 'checkbox' || n.type === 'radio') value.checked = n.checked;
                        if (n.type === 'text') value.value = n.value;
                        if (n.localName === 'textarea') {
                            const {x, y, width, height} = n.getBoundingClientRect();
                            value.bounds = {x,y,width,height};
                        }
                        if (n.localName === 'select') {
                            value.value = n.selectedOptions[0].text;
                            value.expanded = n.matches(':open');
                        }
                        return [n.id,value];
                    }))
            })""", OUTPUTS.get(case.stem, []))
            if case.stem == "Password":
                current, _ = nodes(page)
                state["controls"]["secret"]["mask"] = current[0]["text"]
            trace.append(dict(actions=batch, state=state))
        return dict(boxes=boxes, trace=trace, textRects=ranges)
    finally:
        page.close()


def run_native(cli, case, scale, folder, result, engine):
    expected = result["web"]
    errors = result["errors"] = []

    def invoke(command, *extra):
        proc = subprocess.run([cli, command, case, "--backend", "ruvis", "--scale", str(scale),
                               "--theme", "light", "--engine", engine, "--json", *extra],
                              capture_output=True, encoding="utf8", timeout=300)
        output = proc.stdout
        if case.stem == "Password" and "Marker71" in output:
            errors.append([command, "password leaked through diagnostics or inspection"])
            output = output.replace("Marker71", "[redacted]")
        (folder / (command + ".json")).write_text(output, encoding="utf8")
        if proc.returncode:
            raise RuntimeError((output or proc.stderr)[:1200])
        data = json.loads(output)
        if data.get("ok") is not True:
            raise ValueError(data.get("diagnostics"))
        if data.get("execution") == "shared":
            host = Path(data["executable"])
            stat = host.stat()
            digest = host_digest(host, (stat.st_ino, stat.st_size, stat.st_mtime_ns))
            result.setdefault("sharedHosts", {})[command] = digest
        return data

    def check(what, desired, observed):
        if desired != observed:
            errors.append([what, desired, observed])

    tree = invoke("tree")
    boxes = [n for n in tree["elements"] if n["elementId"]]
    native = result["native"] = {"engine": tree["engine"], "boxes": boxes, "trace": []}
    scripted = "<script" in case.read_text(encoding="utf8")
    check("engine", engine if scripted else "native", tree["engine"])
    check("element IDs", sorted(n["elementId"] for n in expected["boxes"]),
          sorted(n["elementId"] for n in boxes))
    for box in expected["boxes"]:
        ident = box["elementId"]
        other = next((b for b in boxes if b["elementId"] == ident), {})
        for name, value in box.items():
            check(f"{ident}.{name}", value, other.get(name))
        if box.get("password"):
            check("tree protected value", None, other.get("value"))

    steps = [{"screenshot": str(folder / "native.png")}]
    if case.stem == "Password":
        steps.append({"clipboard": "untouched"})
    probes = []
    labels = {b["elementId"]: b["label"] for b in expected["boxes"] if "label" in b}
    for frame in expected["trace"]:
        steps.extend(frame["actions"])
        state = frame["state"]
        if case.stem == "Password" and frame["actions"][0].get("key") in ("Control+c", "Control+x"):
            steps.append({"assertClipboard": "untouched"})
        indices = {}
        for key in state["controls"]:
            indices[key] = len(steps)
            steps.append({"inspect": labels[key]})
        text_indices = []
        for text in state["text"]:
            text_indices.append(len(steps))
            steps.append({"inspect": text})
        probes.append((indices, text_indices))
    scenario = folder / "scenario.json"
    scenario.write_text(json.dumps(steps), encoding="utf8")
    try:
        test = invoke("test", "--scenario", scenario)
        if len(set(result.get("sharedHosts", {}).values())) > 1:
            errors.append(["shared host changed between tree and test"])
        check("scenario length", len(steps), len(test["steps"]))
        check("scenario engine", tree["engine"], test["engine"])
        for i, (indices, text_indices) in enumerate(probes):
            controls = {}
            focus = []
            for key, idx in indices.items():
                info = test["steps"][idx]
                s = info["semantics"]
                check(f"step {i} {key} ID", key, s["elementId"])
                if s["focused"]:
                    focus.append(key)
                current = controls[key] = {}
                if s["role"] in ("Radio", "Checkbox"):
                    current["checked"] = s["checked"]
                elif s["role"] == "TextInput":
                    if s["multiline"]:
                        current["bounds"] = info["bounds"]
                    elif case.stem == "Password":
                        check("protected editor", True, s.get("password"))
                        check("protected value", None, s.get("value"))
                        check("protected selection", "", info["selection"].get("text"))
                        current["mask"] = info["selection"]["display"]
                    else:
                        current["value"] = s["value"]
                elif s["role"] == "Select":
                    current["value"] = s["value"]
                    current["expanded"] = s["expanded"]
            text = [test["steps"][idx]["text"] for idx in text_indices]
            state = dict(focused=focus[0] if len(focus) == 1 else focus or None, text=text, controls=controls)
            native["trace"].append(state)
            check(f"interaction {i}", expected["trace"][i]["state"], state)
    finally:
        if (folder / "native.png").exists():
            result["frames"] = raster.compare(folder, folder / "native.png")
    counts = [f["differentPixels"] for f in result["frames"]]
    if len(counts) == 5 and not any(counts) and not errors:
        result["status"] = "passed"
    print(folder.name, "mismatches", len(errors), "pixels", counts, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", default="ruvue")
    parser.add_argument("--channel", default="chrome")
    parser.add_argument("--engine", choices=("native",), default="native")
    parser.add_argument("--only", nargs="+", choices=CASES, default=CASES)
    parser.add_argument("--reference-only", action="store_true")
    args = parser.parse_args()
    cli = None if args.reference_only else Path(shutil.which(args.cli) or args.cli).resolve(strict=True)
    output = HERE.parent / "target" / "html-parity" / str(time.time_ns())
    output.mkdir(parents=True)
    raster.css.EVIDENCE = output
    print(output, flush=True)
    defaults = output / "Defaults.rv"
    checked = (SOURCE / "Checked.rv").read_text(encoding="utf8")
    defaults.write_text(checked.replace(' class="control"', ''), encoding="utf8")
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel=args.channel)
        data = dict(status="incomplete", chrome=raster.environment(browser), engine=args.engine,
                    cliSha256=hashlib.sha256(cli.read_bytes()).hexdigest() if cli else None, cases=[])
        for scale in (1, 2):
            for name in args.only:
                case = defaults if name == "Defaults" else SOURCE / f"{name}.rv"
                folder = output / f"{name}-{scale}"
                result = dict(case=folder.name, status="failed",
                              sourceSha256=hashlib.sha256(case.read_bytes()).hexdigest())
                data["cases"].append(result)
                try:
                    result["web"] = capture(browser, case, scale, folder)
                    if cli is None:
                        result["status"] = "reference"
                        print(folder.name, "reference", flush=True)
                    else:
                        run_native(cli, case, scale, folder, result, args.engine)
                except Exception as exc:
                    result["error"] = str(exc)
                    print(folder.name, result["error"][:400], flush=True)
                save(output / "report.json", data)
        browser.close()
    passed = "reference" if cli is None else "passed"
    digests = {}
    for item in data["cases"]:
        for digest in item.get("sharedHosts", {}).values():
            engine = item.get("native", {}).get("engine", "unknown")
            digests.setdefault(engine, set()).add(digest)
    data["sharedHosts"] = {e: sorted(values) for e, values in digests.items()}
    frozen = all(len(values) == 1 for values in digests.values())
    data["status"] = passed if frozen and all(c["status"] == passed for c in data["cases"]) else "failed"
    data["summary"] = {
        "cases": len(data["cases"]),
        "frozenHosts": frozen,
        "passed": sum(c["status"] == passed for c in data["cases"]),
        "references": sum(len(e["frames"]) for e in raster.css.REFERENCES.values()),
        "stable": all(e["stable"] for e in raster.css.REFERENCES.values()),
        "boxes": sum(len(c.get("web", {}).get("boxes", [])) for c in data["cases"]),
        "interactions": sum(len(c.get("web", {}).get("trace", [])) for c in data["cases"]),
        "exceptions": sum("error" in c for c in data["cases"]),
        "mismatches": sum(len(c.get("errors", [])) for c in data["cases"]),
    }
    save(output / "report.json", data)
    print(data["summary"], flush=True)
    if data["status"] == "failed":
        raise SystemExit("HTML parity failed. See report.json and the saved frames.")


if __name__ == "__main__":
    main()
