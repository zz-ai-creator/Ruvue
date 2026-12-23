"""Compare native CSS Lite boxes with the same stylesheet in Chromium."""
import argparse
import functools
import os
import platform
import base64
import hashlib
import itertools
import time
import json
from pathlib import Path
import subprocess
import xml.etree.ElementTree as ET

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "crates/ruvue-backend-ruvis/tests/fixtures/parity/Boxes.rv"
OUTPUT = ROOT / "target/css-parity"
HEIGHT = 280


EVIDENCE = OUTPUT / "references" / str(time.time_ns())
REFERENCES = {}


def changed_pixels(diff):
    red, green, blue = diff.split()
    maximum = ImageChops.lighter(ImageChops.lighter(red, green), blue)
    return maximum.width * maximum.height - maximum.histogram()[0]


def reference(page, path):
    """Require a stable browser reference before consulting native pixels."""
    directory = EVIDENCE / path.stem
    directory.mkdir(parents=True, exist_ok=False)
    entry = REFERENCES[path.name] = {"stable": False, "frames": [], "differences": []}
    try:
        page.wait_for_function("""async () => {
            await document.fonts.ready;
            const idle = () => document.getAnimations().every(a =>
                a.playState === "finished" || a.playState === "idle");
            if (!idle()) return false;
            const layout = () => JSON.stringify([...document.body.querySelectorAll("*")]
                .map(n => n.getBoundingClientRect().toJSON()));
            const start = layout();
            await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
            return idle() && document.fonts.status === "loaded" && layout() === start;
        }""", timeout=10000)
        previous = None
        for i in range(5):
            page.evaluate("() => new Promise(resolve => requestAnimationFrame(() => resolve(true)))")
            frame = directory / f"{i}.png"
            payload = page.screenshot(path=frame, caret="hide")
            entry["frames"].append(hashlib.sha256(payload).hexdigest())
            with Image.open(frame) as image:
                current = image.convert("RGB")
            if previous is not None:
                diff = ImageChops.difference(previous, current)
                if bounds := diff.getbbox():
                    diff.save(directory / f"delta-{i-1}-{i}.png")
                    entry["differences"].append({"frame": i, "bounds": bounds})
            previous = current
        if entry["differences"]:
            raise RuntimeError(f"Unstable Web reference {path.name}. See {directory}")
        entry["stable"] = True
        path.write_bytes(payload)
    except Exception as exc:
        entry["error"] = str(exc)
        raise
    finally:
        (directory / "status.json").write_text(json.dumps(entry, indent=2), encoding="utf-8")
        (EVIDENCE / "references.json").write_text(json.dumps(REFERENCES, indent=2), encoding="utf-8")


REFERENCE_CACHE = None
HOSTS = set()
HOST_HITS = 0


@functools.lru_cache(maxsize=1)
def environment():
    """Pin reference data to the actual local font files. No guessed fallback."""
    import sys
    import importlib.metadata
    if os.name != "nt":
        return None
    roots = [Path(os.environ["WINDIR"]) / "Fonts",
             Path(os.environ["LOCALAPPDATA"]) / "Microsoft/Windows/Fonts"]
    if not roots[0].is_dir():
        return None
    fonts = hashlib.sha256()
    for folder in roots:
        for path in sorted(folder.glob("*")):
            if path.is_file():
                fonts.update(path.name.encode())
                fonts.update(hashlib.sha256(path.read_bytes()).digest())
    return [platform.platform(), platform.machine(), fonts.hexdigest(), sys.version,
            importlib.metadata.version("playwright"), hashlib.sha256(Path(__file__).read_bytes()).hexdigest()]


def reference_key(env, browser, source, width, scale, theme):
    return hashlib.sha256(json.dumps([env, browser, source, width, HEIGHT, scale, theme],
                                      sort_keys=True).encode()).hexdigest()


def web(browser, source, width, scale, theme, path):
    # Only the self-contained, script-free boxes fixture has reusable references.
    if not REFERENCE_CACHE or not (env := environment()):
        return render_web(browser, source, width, scale, theme, path)
    key = reference_key(env, [browser.version, REFERENCE_CACHE[1]], source, width, scale, theme)
    cache = REFERENCE_CACHE[0] / (key + ".json")
    try:
        data = json.loads(cache.read_bytes())
        checksum = data.pop("digest")
        if checksum == hashlib.sha256(json.dumps(data, sort_keys=True).encode()).hexdigest() and data["key"] == key:
            pixels = base64.b64decode(data["png"], validate=True)
            if data["frames"] == [hashlib.sha256(pixels).hexdigest()] * 5:
                path.write_bytes(pixels)
                REFERENCES[path.name] = dict(stable=True, frames=data["frames"], differences=[], reused=key)
                return data["boxes"]
    except (OSError, ValueError, KeyError, TypeError, AttributeError):
        pass
    boxes = render_web(browser, source, width, scale, theme, path)
    data = dict(boxes=boxes, key=key, frames=REFERENCES[path.name]["frames"],
                png=base64.b64encode(path.read_bytes()).decode())
    data["digest"] = hashlib.sha256(json.dumps(data, sort_keys=True).encode()).hexdigest()
    cache.parent.mkdir(parents=True, exist_ok=True)
    tmp = cache.with_suffix(f".{os.getpid()}.tmp")
    tmp.write_text(json.dumps(data), encoding="utf8")
    tmp.replace(cache)
    return boxes


def render_web(browser, source, width, scale, theme, path):
    template = ET.fromstring("<root>" + source.replace("<style scoped>", "<style>") + "</root>")
    window = template.find("template/window")
    window.tag = "main"
    css = template.find("style").text
    markup = ET.tostring(window, encoding="unicode", method="html")
    # Only reset UA defaults and map the native window to the viewport.
    reset = "*{box-sizing:border-box}body{margin:0}main{width:100vw;height:100vh}"
    page = browser.new_page(viewport={"width": width, "height": HEIGHT},
                            device_scale_factor=scale, color_scheme=theme)
    try:
        page.set_content(f"<!doctype html><style>{reset}{css}</style>{markup}")
        reference(page, path)
        return page.locator("[aria-label]").evaluate_all(r"""nodes => nodes.map(node => {
          const {x,y,width,height} = node.getBoundingClientRect();
          const rgb = getComputedStyle(node).backgroundColor.match(/\d+/g);
          const background = '#' + rgb.map(n => Number(n).toString(16).padStart(2,'0')).join('');
          return {label: node.getAttribute('aria-label'), bounds:{x,y,width,height}, background};
        })""")
    finally:
        page.close()


def native(cli, path, width, scale, theme, expected, image):
    actions = [{"inspect": node["label"]} for node in expected]
    actions.append({"screenshot": str(image)})
    scenario = path.with_suffix(".json")
    scenario.write_text(json.dumps(actions), encoding="utf-8")
    args = [cli, "test", path, "--backend", "ruvis", "--scenario", scenario,
            "--width", str(width), "--scale", str(scale), "--theme", theme, "--json"]
    global HOST_HITS
    result = subprocess.run(args, capture_output=True, encoding="utf-8", timeout=300)
    if result.returncode:
        raise RuntimeError(result.stdout or result.stderr)
    data = json.loads(result.stdout)
    # The CLI owns the host lease, input validation and RVUI transport.
    # Count only actual cache hits on the same native host across fresh processes.
    if data.get("execution") == "shared" and data.get("requiresVm") is False and data.get("executable"):
        binary = data["executable"]
        if data.get("cached") and binary in HOSTS:
            HOST_HITS += 1
        HOSTS.add(binary)
    if len(data["steps"]) != len(actions) or not all(s["ok"] for s in data["steps"]):
        raise RuntimeError(data)
    steps = data["steps"][:-1]
    return [dict(label=s["label"], bounds=s["bounds"], background=s["style"]["background"])
            for s in steps]


def compare_boxes(baseline, observed):
    errors = []
    max_delta = 0
    for a, b in zip(baseline, observed, strict=True):
        label = a["label"]
        if b["label"] != label:
            errors.append([label, "identity", b["label"]])
        for prop, n in a["bounds"].items():
            delta = abs(b["bounds"][prop] - n)
            max_delta = max(delta, max_delta)
            if delta > 1:
                errors.append([label, prop, n, b["bounds"][prop]])
        if a["background"] != b["background"]:
            errors.append([label, "background", a["background"], b["background"]])
    return errors, max_delta


def run(browser, cli, source, width, scale, theme, direction):
    case = f"{width}-{scale}-{theme}-{direction}"
    sample = source.replace("direction: ltr", f"direction: {direction}")
    path = OUTPUT / f"{direction}.rv"
    path.write_text(sample, encoding="utf-8")
    ref, actual = (OUTPUT / f"{case}-{kind}.png" for kind in ("web", "native"))
    baseline = web(browser, sample, width, scale, theme, ref)
    observed = native(cli, path, width, scale, theme, baseline, actual)
    errors, max_delta = compare_boxes(baseline, observed)
    left = Image.open(ref).convert("RGB")
    right = Image.open(actual).convert("RGB")
    if left.size != right.size:
        raise ValueError(f"Unexpected dimensions {left.size} / {right.size}")
    diff = ImageChops.difference(left, right)
    diff.save(OUTPUT / f"{case}-diff.png")
    for a in baseline:
        label = a["label"]
        r = a["bounds"]
        # Sample the unobstructed interior of each solid leaf, away from edges.
        if label not in ("Field", "Row", "Grid"):
            xy = tuple(int(scale * (r[k] + r[d] / 2)) for k, d in (("x", "width"), ("y", "height")))
            if left.getpixel(xy) != right.getpixel(xy):
                errors.append([label, "pixel", left.getpixel(xy), right.getpixel(xy)])
    # Geometry APIs may report fractional edges even where painting snaps to pixels.
    row = next(a["bounds"] for a in baseline if a["label"] == "Row")
    y = int((row["y"] + row["height"] / 2) * scale)

    def gap(image):
        xs = [x for x in range(image.width) if image.getpixel((x, y)) == (136, 136, 136)]
        return [min(xs), max(xs) + 1] if xs else None

    edges = dict(web=gap(left), native=gap(right))
    if not all(edges.values()) or edges["web"] != edges["native"]:
        errors.append(["Row", "physicalGap", edges])
    if all(edges.values()):
        widths = {kind: (v[1] - v[0]) / scale for kind, v in edges.items()}
        if widths["web"] != 9 or widths["native"] != 9:
            errors.append(["Row", "logicalGapWidth", widths])
    else:
        widths = None
    top = next(a["bounds"]["y"] for a in baseline if a["label"] == "Field")
    border = (width * scale // 2, int(top * scale))
    if left.getpixel(border) != right.getpixel(border):
        errors.append(["Field", "border"])
    red, green, blue = diff.split()
    changes = ImageChops.lighter(red, ImageChops.lighter(green, blue))
    diff_count = diff.width * diff.height - changes.histogram()[0]
    result = dict(case=case, maxLogicalDelta=max_delta, errors=errors, web=baseline,
                  native=observed, gapEdges=edges, logicalGap=widths, differentPixels=diff_count)
    print(case, max_delta, errors, flush=True)
    return result


def controls(browser, cli, scale):
    entry = SOURCE.with_name("Editor.rv")
    source = entry.read_text(encoding="utf-8")
    css = source.split("<style scoped>")[1].split("</style>")[0]
    states = ("rest", "focus", "press", "pointer")
    def path(state, kind):
        return OUTPUT / f"controls-{scale}-{state}-{kind}.png"

    page = browser.new_page(viewport={"width": 240, "height": 120}, device_scale_factor=scale)
    try:
        page.set_content('<!doctype html><style>*{box-sizing:border-box}body{margin:0}' + css +
                         '</style><body class="page"><input class="field dark" value="MMMM">'
                         '<button class="toggle" tabindex="0">Change colors</button></body>')
        reference(page, path("rest", "web"))
        page.keyboard.press("Tab")
        page.keyboard.press("Tab")
        reference(page, path("focus", "web"))
        page.mouse.move(120, 72)
        page.mouse.down()
        reference(page, path("press", "web"))
        page.mouse.up()
        page.mouse.click(200, 30)
        page.mouse.move(120, 72)
        page.mouse.down()
        reference(page, path("pointer", "web"))
    finally:
        page.close()

    def shot(state):
        return {"screenshot": str(path(state, "native"))}

    steps = [shot("rest"), {"key": "Tab"}, {"key": "Tab"}, {"assertFocused": "Change colors"},
             shot("focus"), {"hover": "Change colors"}, {"press": "Change colors"}, shot("press"),
             {"release": "Change colors"}, {"click": "Change colors"}, {"clickAt": [200, 30]}, {"hover": "Change colors"},
             {"press": "Change colors"}, shot("pointer"), {"release": "Change colors"}, {"click": "Change colors"}]
    steps.extend(json.loads(entry.with_suffix(".json").read_text(encoding="utf-8")))
    scenario = OUTPUT / f"controls-{scale}.json"
    scenario.write_text(json.dumps(steps), encoding="utf-8")
    args = [cli, "test", entry, "--backend", "ruvis", "--scenario", scenario,
            "--scale", str(scale), "--json"]
    result = subprocess.run(args, capture_output=True, encoding="utf-8", timeout=300)
    if result.returncode:
        raise RuntimeError(result.stdout or result.stderr)
    checks = []
    for state in states:
        web_image, native_image = [Image.open(path(state, k)).convert("RGB") for k in ("web", "native")]
        ImageChops.difference(web_image, native_image).save(path(state, "diff"))
        errors = []
        samples = {}
        for name, (x, y) in dict(editorBorder=(120, 12), editorFill=(180, 32),
                                 border=(120, 91), fill=(212, 72),
                                 innerBottom=(120, 90), innerTop=(120, 53),
                                 innerLeft=(13, 72), innerRight=(226, 72),
                                 insideLeft=(14, 72), insideRight=(225, 72),
                                 insideTop=(120, 54), insideBottom=(120, 89)).items():
            a, b = [image.getpixel((x * scale, y * scale)) for image in (web_image, native_image)]
            samples[name] = [a, b]
            if a != b:
                errors.append(name)
        peak = max(native_image.crop((13*scale, 14*scale, 110*scale, 50*scale)).getextrema()[0])
        if peak != 255:
            errors.append("editorText")
        checks.append(dict(state=state, scale=scale, samples=samples, errors=errors))
        print("controls", state, scale, errors, flush=True)
    return checks


def text_direction(browser, cli, scale, direction):
    entry = SOURCE.with_name("Editor.rv")
    sample = entry.read_text(encoding="utf-8").replace('ref("MMMM")', 'ref("HHHH")')
    sample = sample.replace(".page {", ".page { direction: " + direction + ";")
    css = sample.split("<style scoped>")[1].split("</style>")[0]
    stem = f"editor-{scale}-{direction}"
    path = OUTPUT / (stem + ".rv")
    path.write_text(sample, encoding="utf-8")
    web_path = OUTPUT / (stem + "-web.png")
    native_path = OUTPUT / (stem + "-native.png")
    page = browser.new_page(viewport={"width": 240, "height": 120}, device_scale_factor=scale)
    try:
        page.set_content('<!doctype html><style>*{box-sizing:border-box}body{margin:0}' + css +
                         '</style><body class="page"><input class="field dark" value="HHHH"></body>')
        reference(page, web_path)
    finally:
        page.close()
    args = [cli, "render", path, "--backend", "ruvis", "--scale", str(scale),
            "--output", native_path, "--json"]
    result = subprocess.run(args, capture_output=True, encoding="utf-8", timeout=300)
    if result.returncode:
        raise RuntimeError(result.stdout or result.stderr)
    def ink_box(p):
        image = Image.open(p).convert("L").crop((14*scale, 14*scale, 226*scale, 50*scale))
        bounds = image.point(lambda v: 255 if v >= 128 else 0).getbbox()
        if not bounds:
            raise RuntimeError("Missing editor text")
        return [14 + v / scale for v in bounds]
    a, b = ink_box(web_path), ink_box(native_path)
    errors = [i for i in range(4) if abs(a[i] - b[i]) > 1]
    print(stem, a, b, errors, flush=True)
    return dict(case=stem, web=a, native=b, errors=errors)


def oracle(key, native, web, references):
    # Each digest is derived from Chrome alone. Neither side can compensate for
    # a regression in the other, including when both drift to identical RGB.
    actual = dict(desktop=hashlib.sha256(native).hexdigest(),
                  hosted=hashlib.sha256(web).hexdigest())
    expected = references[key]
    errors = [f"{key} diverged from {side} Chrome" for side in actual if expected[side] != actual[side]]
    print("Chrome references", key, actual, "live equal", native == web, flush=True)
    return errors, dict(digests=actual, liveEqual=native == web)


def within(browser, cli, scale, references=None):
    entry = SOURCE.with_name("Within.rv")
    css = entry.read_text(encoding="utf-8").split("<style scoped>")[1].split("</style>")[0]
    page = browser.new_page(viewport={"width": 240, "height": 120}, device_scale_factor=scale)
    steps = []
    states = []

    def path(state, kind):
        return OUTPUT / f"within-{scale}-{state}-{kind}.png"

    def sample(state, *actions):
        states.append(state)
        reference(page, path(state, "web"))
        steps.extend(actions)
        steps.append({"screenshot": str(path(state, "native"))})

    try:
        page.set_content('<!doctype html><style>*{box-sizing:border-box}body{margin:0}' + css +
                         '</style><body class="page"><div class="group"><div class="inner">'
                         '<input class="editor" value="Test"></div><div class="bar"></div>'
                         '</div><div class="bar plain"></div>'
                         '<div class="swatch light"><div class="layer pale"></div><div class="layer pale paired"></div></div>'
                         '<div class="swatch dark"><div class="layer dim"></div><div class="layer dim paired"></div></div>'
                         '<div class="swatch contrast"><div class="layer bright"></div><div class="layer bright paired"></div></div></body>')
        sample("rest")
        page.mouse.move(50, 25)
        sample("hover", {"pointerMove": [50, 25]})
        page.mouse.down()
        sample("active", {"pointerDown": [50, 25]})
        page.mouse.up()
        sample("focus-hover", {"pointerUp": [50, 25]})
        page.mouse.move(90, 95)
        sample("focus", {"pointerMove": [90, 95]})
        page.mouse.click(90, 95)
        sample("blur", {"pointerDown": [90, 95]}, {"pointerUp": [90, 95]})
        page.mouse.move(100, 54)
        sample("plain-hover", {"pointerMove": [100, 54]})
        page.mouse.down()
        sample("plain-active", {"pointerDown": [100, 54]})
        page.mouse.up()
        sample("plain-release", {"pointerUp": [100, 54]})
    finally:
        page.close()
    scenario = OUTPUT / f"within-{scale}.json"
    scenario.write_text(json.dumps(steps), encoding="utf-8")
    result = subprocess.run([cli, "test", entry, "--backend", "ruvis", "--scenario", scenario,
                    "--scale", str(scale), "--json"], timeout=300, capture_output=True, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(result.stdout or result.stderr)
    for state in states:
        samples = {}
        for kind in ("native", "web"):
            with Image.open(path(state, kind)) as image:
                rgb = image.convert("RGB")
                samples[kind] = [rgb.getpixel((100 * scale, y * scale)) for y in (50, 54, 64, 80, 96)]
                samples[kind].extend(rgb.getpixel((160 * scale, y * scale)) for y in (64, 80, 96))
        proof = {}
        if references is None:
            errors = [] if samples["native"] == samples["web"] else ["bar, sibling or opacity color"]
        else:
            def encode(side):
                return json.dumps(samples[side], separators=(",", ":")).encode()
            errors, proof = oracle(f"within-{scale}-{state}", encode("native"), encode("web"), references)
        print("within", scale, state, samples, errors, flush=True)
        yield dict(state=state, scale=scale, errors=errors, **proof, **samples)


def vector(browser, cli, scale):
    entry = SOURCE.parent.parent / "key-route/Vector.rv"
    src = entry.read_text(encoding="utf-8")
    css = src.split("<style scoped>")[1].split("</style>")[0]
    markup = src[src.index("<svg "):src.index("</svg>") + 6]
    page = browser.new_page(viewport={"width": 80, "height": 60}, device_scale_factor=scale)
    steps = []
    def path(state, side):
        return OUTPUT / f"vector-{scale}-{state}-{side}.png"
    try:
        page.set_content('<!doctype html><style>body{margin:0;display:flex}' + css +
                         '</style><body class="page">' + markup + '</body>')
        for state in ("rest", "hover"):
            if state == "hover":
                page.mouse.move(10, 10)
                steps.append({"pointerMove": [10, 10]})
            reference(page, path(state, "web"))
            steps.append({"screenshot": str(path(state, "native"))})
    finally:
        page.close()
    scenario = OUTPUT / f"vector-{scale}.json"
    scenario.write_text(json.dumps(steps), encoding="utf-8")
    result = subprocess.run([cli, "test", entry, "--backend", "ruvis", "--scenario", scenario,
                             "--scale", str(scale), "--json"], timeout=300, capture_output=True, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(result.stdout or result.stderr)
    for state in ("rest", "hover"):
        samples = {}
        for side in ("web", "native"):
            with Image.open(path(state, side)) as im:
                rgb = im.convert("RGB")
                bg = Image.new("RGB", rgb.size, "white")
                samples[side] = (ImageChops.difference(rgb, bg).getbbox(),
                                 rgb.getpixel((10 * scale, 10 * scale)))
        errors = [] if samples["web"] == samples["native"] and samples["web"][0] else ["vector bounds or color"]
        print("vector", scale, state, samples, errors, flush=True)
        yield dict(state=state, scale=scale, errors=errors, **samples)


def inline_deltas(web, nodes):
    """Compare unrounded intrinsic layout, independently of rasterization."""
    texts = [node for node in nodes if node["text"]]
    if not web or [row["text"] for row in web] != [node["text"] for node in texts]:
        raise ValueError("Missing, reordered or unexpected text nodes")
    rows = []
    for expected, node in zip(web, texts):
        bounds = node["layoutBounds"]
        dx = bounds["x"] - expected["x"]
        dw = bounds["width"] - expected["width"]
        rows.append(dict(web=expected, native=bounds, xDelta=dx, widthDelta=dw, rightDelta=dx+dw))
    return rows


def inline_widths(browser, cli, scale, entry, source):
    source = source.replace("<style scoped>", "<style>")
    doc = ET.fromstring("<root>" + source + "</root>")
    window = doc.find("template/window")
    viewport = {key: int(window.get(key).removesuffix("px")) for key in ("width", "height")}
    for text in window.iter("text"):
        text.tag = "span"
    markup = ET.tostring(window.find("div"), encoding="unicode", method="html")
    page = browser.new_page(viewport=viewport, device_scale_factor=scale)
    try:
        page.set_content("<!doctype html><style>body{margin:0}" + doc.find("style").text + "</style>" + markup)
        reference(page, OUTPUT / f"inline-widths-{scale}.png")
        web = page.locator("span").evaluate_all("""items => items.map(item => {
            const {x, width} = item.getBoundingClientRect();
            const context = document.createElement("canvas").getContext("2d");
            context.font = getComputedStyle(item).font;
            return {text:item.textContent, x, width, advance:context.measureText(item.textContent).width};
        })""")
    finally:
        page.close()
    result = subprocess.run([cli, "tree", entry, "--backend", "ruvis", "--scale", str(scale), "--json"],
                            timeout=300, capture_output=True, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(result.stdout or result.stderr)
    rows = inline_deltas(web, json.loads(result.stdout)["elements"])
    errors = [r["web"]["text"] for r in rows if r["xDelta"] or r["widthDelta"]]
    print("inline widths", scale, "right edge deltas", [r["rightDelta"] for r in rows], errors, flush=True)
    return dict(scale=scale, rows=rows, errors=errors)


def baseline(browser, cli, scale):
    entry = SOURCE.with_name("Baseline.rv")
    doc = ET.fromstring("<root>" + entry.read_text(encoding="utf-8").replace("<style scoped>", "<style>") + "</root>")
    window = doc.find("template/window")
    window.tag = "main"
    for text in window:
        text.tag = "span"
    markup = ET.tostring(window, encoding="unicode", method="html")
    web_png, native_png = [OUTPUT / f"baseline-{scale}-{side}.png" for side in ("web", "native")]
    page = browser.new_page(viewport={"width": 200, "height": 72}, device_scale_factor=scale)
    try:
        page.set_content("<!doctype html><style>body{margin:0}" + doc.find("style").text + "</style>" + markup)
        reference(page, web_png)
    finally:
        page.close()
    result = subprocess.run([cli, "render", entry, "--backend", "ruvis", "--output", native_png,
                             "--scale", str(scale), "--json"], timeout=300, capture_output=True, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(result.stdout or result.stderr)
    rows = []
    for path in (web_png, native_png):
        with Image.open(path) as im:
            ink = ImageChops.invert(im.convert("L"))
            rows.append([ink.crop((x*scale, 0, (x+100)*scale, 72*scale)).getbbox()[3] for x in (0, 100)])
    errors = [] if rows[0] == rows[1] else ["mixed-size baseline"]
    print("baseline", scale, rows, errors, flush=True)
    return dict(scale=scale, web=rows[0], native=rows[1], errors=errors)


def edges(browser, cli, scale, references=None):
    entry = SOURCE.with_name("Edges.rv")
    doc = ET.fromstring("<root>" + entry.read_text(encoding="utf-8").replace("<style scoped>", "<style>") + "</root>")
    window = doc.find("template/window")
    window.tag = "main"
    markup = ET.tostring(window, encoding="unicode", method="html")
    page = browser.new_page(viewport={"width": 240, "height": 120}, device_scale_factor=scale)
    states = {"rest": (2, 2), "horizontal": (88, 70), "vertical": (182, 88), "clipped": (88, 88)}
    points = [(48, 18), (78, 48), (48, 78), (18, 48), (130, 48),
              (88, 70), (70, 88), (88, 88), (182, 88), (200, 70), (200, 88)]
    steps = []

    def path(state, side):
        return OUTPUT / f"edges-{scale}-{state}-{side}.png"

    try:
        page.set_content("<!doctype html><style>*{box-sizing:border-box}body{margin:0}" +
                         doc.find("style").text + "</style>" + markup)
        for state, point in states.items():
            page.mouse.move(*point)
            reference(page, path(state, "web"))
            steps.extend([{"pointerMove": list(point)}, {"screenshot": str(path(state, "native"))}])
    finally:
        page.close()
    scenario = OUTPUT / f"edges-{scale}.json"
    scenario.write_text(json.dumps(steps), encoding="utf-8")
    result = subprocess.run([cli, "test", entry, "--backend", "ruvis", "--scenario", scenario,
                             "--scale", str(scale), "--json"], timeout=300, capture_output=True, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(result.stdout or result.stderr)
    for state in states:
        samples = {}
        for side in ("web", "native"):
            with Image.open(path(state, side)) as image:
                rgb = image.convert("RGB")
                samples[side] = [rgb.getpixel((x * scale, y * scale)) for x, y in points]
        errors = [point for point, a, b in zip(points, samples["web"], samples["native"]) if a != b]
        with Image.open(path(state, "web")) as web_image, Image.open(path(state, "native")) as native_image:
            if web_image.size != native_image.size:
                raise RuntimeError("Edge reference dimensions changed")
            diff = ImageChops.difference(web_image.convert("RGB"), native_image.convert("RGB"))
            diff.save(path(state, "diff"))
            changed = changed_pixels(diff)
            maximum = [hi for _, hi in diff.getextrema()]
            proof = {}
            if references is not None:
                if web_image.size != (240 * scale, 120 * scale):
                    raise RuntimeError("Unexpected size for the pinned RGB reference")
                drift, proof = oracle(f"edges-{scale}-{state}", native_image.convert("RGB").tobytes(),
                                      web_image.convert("RGB").tobytes(), references)
                errors.extend(drift)
            elif changed:
                errors.append("full-frame RGB mismatch")
        print("edges", scale, state, changed, maximum, errors, flush=True)
        yield dict(state=state, scale=scale, points=points, errors=errors,
                   differentPixels=changed, maxChannelDelta=maximum, **proof, **samples)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", default="ruvue")
    parser.add_argument("--channel", choices=("chrome", "msedge", "chromium"), default="chrome")
    parser.add_argument("--inline-widths", action="store_true", help="Run the intrinsic text layout suite alone")
    global REFERENCE_CACHE, OUTPUT, EVIDENCE
    parser.add_argument("--case", choices=["boxes","vectors","edges","baselines","groups","editors","controls"])
    parser.add_argument("--reuse-references", action="store_true")
    options = parser.parse_args()
    if options.case and options.inline_widths:
        parser.error("Select either a case or intrinsic widths")
    if options.reuse_references or os.getenv("RUVUE_FP") == "1":
        REFERENCE_CACHE = (OUTPUT / "reference-cache", options.channel)
    if options.case or options.reuse_references:
        OUTPUT = OUTPUT / "runs" / f"{time.time_ns()}-{os.getpid()}"
        EVIDENCE = OUTPUT / "references"
        EVIDENCE.mkdir(parents=True)

    OUTPUT.mkdir(parents=True, exist_ok=True)
    fixture = SOURCE.with_name("InlineWidths.rv") if options.inline_widths else SOURCE
    source = fixture.read_text(encoding="utf-8")
    report_file = OUTPUT / ("inline-widths.json" if options.inline_widths else "report.json")
    report_file.write_text(json.dumps({"status": "incomplete", "evidence": EVIDENCE.relative_to(OUTPUT).as_posix()}),
                           encoding="utf-8")
    print("Reference evidence", EVIDENCE, flush=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel=options.channel)
        references = None
        if os.getenv("RUVUE_CI_CHROME") == "hosted" and not options.inline_widths:
            if options.channel != "chrome" or os.getenv("GITHUB_ACTIONS") != "true":
                raise RuntimeError("Hosted references require Chrome on GitHub Actions")
            references = json.loads(Path(__file__).with_name("ci-chrome.json").read_bytes())["references"]
        if options.inline_widths:
            suites = {"cases": [inline_widths(browser, options.cli, scale, fixture, source) for scale in (1, 2)]}
        else:
            cases = itertools.product((320, 640), (1, 2), ("light", "dark"), ("ltr", "rtl"))
            checks = {
                "boxes": lambda: [run(browser, options.cli, source, *params) for params in cases],
                "controls": lambda: [row for scale in (1, 2) for row in controls(browser, options.cli, scale)],
                "editors": lambda: [text_direction(browser, options.cli, scale, direction)
                                    for scale in (1, 2) for direction in ("ltr", "rtl")],
                "groups": lambda: [row for scale in (1, 2) for row in within(browser, options.cli, scale, references)],
                "vectors": lambda: [row for scale in (1, 2) for row in vector(browser, options.cli, scale)],
                "edges": lambda: [row for scale in (1, 2) for row in edges(browser, options.cli, scale, references)],
                "baselines": lambda: [baseline(browser, options.cli, scale) for scale in (1, 2)],
            }
            suites = {("cases" if name == "boxes" else name): fn() for name, fn in checks.items()
                      if options.case is None or options.case == name}
        if references is not None:
            for group, prefix in (("groups", "within"), ("edges", "edges")):
                if group in suites:
                    actual = [f"{prefix}-{r['scale']}-{r['state']}" for r in suites[group]]
                    expected = [k for k in references if k.startswith(prefix + "-")]
                    if not expected or sorted(actual) != sorted(expected):
                        raise RuntimeError(f"Incomplete Chrome reference coverage for {group}")
        failed = any(case["errors"] for group in suites.values() for case in group)
        report = dict(comparison="dual" if references is not None else "live",
                      hostHits=HOST_HITS, status="failed" if failed else "passed", references=REFERENCES,
                      evidence=EVIDENCE.relative_to(OUTPUT).as_posix(), browser=browser.version,
                      channel=options.channel, fixture=hashlib.sha256(source.encode()).hexdigest(),
                      **suites)
        browser.close()
    payload = json.dumps(report, indent=2)
    (EVIDENCE / "report.json").write_text(payload, encoding="utf-8")
    report_file.write_text(payload, encoding="utf-8")
    if failed:
        raise SystemExit("CSS parity checks failed")


if __name__ == "__main__":
    main()
