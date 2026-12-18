"""Compare built-in tags against Chrome at 1x and 2x without layout or pixel tolerances."""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import shutil
import subprocess
import time
import xml.etree.ElementTree as ET

from playwright.sync_api import sync_playwright

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "fixtures" / "tag-parity"
spec = importlib.util.spec_from_file_location("raster_parity", HERE / "raster-parity.py")
raster = importlib.util.module_from_spec(spec)
spec.loader.exec_module(raster)


def actions(boxes):
    for box in boxes:
        if box.get("disabled") is False:
            yield [{"key": "Tab"}]
    for box in boxes:
        if box["elementId"] == "activate":
            rect = box["layoutBounds"]
            point = [rect["x"] + rect["width"] / 2, rect["y"] + rect["height"] / 2]
            for key in ("Enter", "Space"):
                yield [{"keyDown": key}]
                yield [{"keyUp": key}]
            yield [{"pointerDown": point}]
            yield [{"pointerUp": point}]
        if box["type"] == "label":
            rect = box["layoutBounds"]
            point = [rect["x"] + 6, rect["y"] + rect["height"] / 2]
            yield [{"clickAt": point}]
            yield [{"type": "A"}, {"key": "Enter"}, {"type": "B"}]


def capture(browser, case, scale, folder):
    # XML parsing requires values even for HTML boolean attributes.
    content = case.read_text(encoding="utf8").replace("<style scoped>", "<style>")
    content = content[content.index("<template>"):]
    content = content.replace('@click="activate"', 'data-click="activate"')
    root = ET.fromstring("<root>" + content.replace(" disabled>", ' disabled="">') + "</root>")
    window = root.find("template/window")
    viewport = {key: int(window.attrib.pop(key).removesuffix("px")) for key in ("width", "height")}
    window.tag = "main"
    if case.stem == "Activation":
        window.find("div[@id='count']").text = "0"
    page = browser.new_page(viewport=viewport, device_scale_factor=scale, color_scheme="light")
    try:
        # The reset standardizes only the viewport and sizing convention. All
        # divs without a display declaration use the browser's default layout.
        reset = "*{box-sizing:border-box}body{margin:0}main{width:100vw;height:100vh}"
        markup = ET.tostring(window, method="html", encoding="unicode")
        page.set_content("<!doctype html><style>" + reset + root.find("style").text + "</style>" + markup)
        if case.stem == "Activation":
            page.evaluate("""() => {
                const count = document.getElementById("count");
                document.querySelector('[data-click="activate"]').addEventListener("click", () => {
                    count.textContent = Number(count.textContent) + 1;
                });
            }""")
        raster.css.reference(page, folder.with_suffix(".png"))
        boxes = page.locator("[id]").evaluate_all("""nodes => nodes.map(node => {
            const {x,y,width,height} = node.getBoundingClientRect();
            return {elementId:node.id, type:node.localName,
                display:getComputedStyle(node).display, layoutBounds:{x,y,width,height}};
        })""")
        text_rects = page.locator("[id]").evaluate_all("""nodes => Object.fromEntries(
            nodes.filter(n => n.childElementCount === 0 && n.textContent).map(n => {
                const r = document.createRange();
                r.selectNodeContents(n);
                return [n.id, [...r.getClientRects()].map(b => b.toJSON())];
            }))""")
        if not boxes or len(boxes) != len({n["elementId"] for n in boxes}):
            raise ValueError("A fixture must identify its elements uniquely")
        # Read control names, roles and disabled states from the browser's
        # accessibility tree. Do not infer them from source attributes.
        controls = [box for box in boxes if box["type"] in ("button", "input", "textarea")]
        trace = []
        if controls:
            session = page.context.new_cdp_session(page)
            doc = session.send("DOM.getDocument")["root"]["nodeId"]
            for box in controls:
                node = session.send("DOM.querySelector", {"nodeId": doc, "selector": "#" + box["elementId"]})
                ax = session.send("Accessibility.getPartialAXTree",
                                  {"nodeId": node["nodeId"], "fetchRelatives": False})["nodes"][0]
                attributes = {p["name"]: p["value"].get("value") for p in ax["properties"]}
                role = {"textbox": "TextInput", "button": "Button"}[ax["role"]["value"]]
                if role == "TextInput":
                    box["multiline"] = attributes["multiline"]
                box.update(label=ax["name"]["value"], role=role,
                           disabled=attributes.get("disabled", False))
            session.detach()
            for box in boxes:
                if box["type"] == "label":
                    box["labelFor"] = page.locator("#" + box["elementId"]).evaluate("e => e.control.id")
            for batch in actions(boxes):
                for step in batch:
                    if "key" in step:
                        page.keyboard.press(step["key"])
                    elif "keyDown" in step:
                        page.keyboard.down(step["keyDown"])
                    elif "keyUp" in step:
                        page.keyboard.up(step["keyUp"])
                    elif "pointerDown" in step:
                        page.mouse.move(*step["pointerDown"])
                        page.mouse.down()
                    elif "pointerUp" in step:
                        page.mouse.move(*step["pointerUp"])
                        page.mouse.up()
                    elif "type" in step:
                        page.keyboard.insert_text(step["type"])
                    else:
                        page.mouse.click(*step["clickAt"])
                trace.append(page.evaluate("""() => ({
                    focused: document.activeElement.id,
                    count: document.getElementById('count')?.textContent ?? null,
                    values: Object.fromEntries([...document.querySelectorAll('input,textarea')]
                        .map(node => [node.id, node.value]))
                })"""))
        return {"boxes": boxes, "trace": trace, "textRects": text_rects}
    finally:
        page.close()


def native(cli, case, scale, folder, expected, engine):
    def invoke(command, *extra):
        proc = subprocess.run([cli, command, case, "--backend", "ruvis", "--scale", str(scale),
                               "--theme", "light", "--engine", engine, "--json", *extra], capture_output=True,
                              encoding="utf8", timeout=300)
        (folder / (command + ".json")).write_text(proc.stdout, encoding="utf8")
        if proc.returncode:
            raise RuntimeError((proc.stdout or proc.stderr)[:1200])
        value = json.loads(proc.stdout)
        if not value["ok"]:
            raise ValueError(value.get("diagnostics"))
        return value

    tree = invoke("tree")
    steps = [{"screenshot": str(folder / "native.png")}]
    controls = [box for box in expected["boxes"] if "role" in box]
    for batch, state in zip(actions(expected["boxes"]), expected["trace"], strict=True):
        steps.extend(batch)
        if state["count"] is not None:
            steps.append({"inspect": state["count"]})
        steps.extend({"inspect": b["label"]} for b in controls)
    scenario = folder / "scenario.json"
    scenario.write_text(json.dumps(steps), encoding="utf8")
    report = invoke("test", "--scenario", scenario)
    trace = []
    inspections = iter(s for s in report["steps"] if s["action"] == "inspect")
    for state in expected["trace"]:
        count = next(inspections)["text"] if state["count"] is not None else None
        states = [next(inspections)["semantics"] for _ in controls]
        active = [s["elementId"] for s in states if s["focused"]]
        values = {s["elementId"]: s["value"] for s in states if s["role"] == "TextInput"}
        trace.append({"focused": active[0] if len(active) == 1 else active, "values": values, "count": count})
    if tree["engine"] != report["engine"]:
        raise ValueError("Inconsistent native execution engines")
    return {"boxes": [e for e in tree["elements"] if e["elementId"]],
            "trace": trace, "engine": tree["engine"]}


def compare(expected, actual):
    errors = []
    expected_ids = {node["elementId"] for node in expected["boxes"]}
    for box in actual["boxes"]:
        if box["elementId"] not in expected_ids:
            errors.append([box["elementId"], "unexpected element"])
    for node in expected["boxes"]:
        key = node["elementId"]
        candidates = [n for n in actual["boxes"] if n["elementId"] == key]
        if len(candidates) != 1:
            errors.append([key, "matches", 1, len(candidates)])
            continue
        other = candidates[0]
        for name in ("type", "layoutBounds", "role", "label", "disabled", "labelFor", "multiline"):
            if name in node and node[name] != other.get(name):
                errors.append([key, name, node[name], other.get(name)])
    for i, (web, native) in enumerate(zip(expected["trace"], actual["trace"], strict=True)):
        if web != native:
            errors.append(["interaction", i, web, native])
    return errors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", default="ruvue")
    parser.add_argument("--channel", default="chrome")
    parser.add_argument("--engine", choices=("quickjs", "v8"), default="quickjs")
    args = parser.parse_args()
    cli = Path(shutil.which(args.cli) or args.cli).resolve(strict=True)
    output = HERE.parent / "target" / "tag-parity" / str(time.time_ns())
    output.mkdir(parents=True)
    raster.css.EVIDENCE = output
    print(output, flush=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel=args.channel)
        data = dict(status="incomplete", chrome=raster.environment(browser), engine=args.engine,
                    cliSha256=hashlib.sha256(cli.read_bytes()).hexdigest(), cases=[])

        def save():
            (output / "report.json").write_text(json.dumps(data, indent=2), encoding="utf8")

        save()
        # Keep the browser's default textarea resize grip in Fields. Compare
        # an explicit author opt-out separately, with identical CSS in both UIs.
        fixed = output / "FieldsFixed.ruvue"
        fields = (SOURCE / "Fields.ruvue").read_text(encoding="utf8")
        fixed.write_text(fields.replace("</style>", ".notes { resize: none; }\n</style>"), encoding="utf8")
        fixtures = [SOURCE / (name + ".ruvue") for name in ("Blocks", "Content", "Buttons", "Fields", "Activation")]
        fixtures.append(fixed)
        for scale in (1, 2):
            for case in fixtures:
                folder = output / f"{case.stem}-{scale}"
                result = {"case": folder.name, "status": "failed",
                          "sourceSha256": hashlib.sha256(case.read_bytes()).hexdigest()}
                data["cases"].append(result)
                try:
                    result["web"] = capture(browser, case, scale, folder)
                    result["native"] = native(cli, case, scale, folder, result["web"], args.engine)
                    result["errors"] = compare(result["web"], result["native"])
                    result["frames"] = raster.compare(folder, folder / "native.png")
                    counts = [frame["differentPixels"] for frame in result["frames"]]
                    if not result["errors"] and not any(counts):
                        result["status"] = "passed"
                    print(folder.name, "mismatches", len(result["errors"]), "pixels", counts, flush=True)
                except Exception as exc:
                    result["error"] = str(exc)
                    print(folder.name, result["error"][:300], flush=True)
                save()
        browser.close()
    data["status"] = "passed" if all(c["status"] == "passed" for c in data["cases"]) else "failed"
    save()
    if data["status"] != "passed":
        raise SystemExit("Tag parity failed. See report.json and the saved frames.")


if __name__ == "__main__":
    main()
