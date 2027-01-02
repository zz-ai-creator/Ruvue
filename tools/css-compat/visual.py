"""Compare pinned CSS in native Ruvis and Chromium, with no CSS preprocessing."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import shutil
import browser_case

from PIL import Image, ImageChops, ImageStat, ImageDraw
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parent
OUT = ROOT / "results" / "visual"
SAMPLES = json.loads((ROOT / "samples.json").read_bytes())
WIDTHS = (639, 640, 767, 768, 1023, 1024)
RESPONSIVE = dict(file="output-responsive.css",
                  sha256="61485a39ee22352d636338f0ad078d7bdebb9304e6185f4e6681396c83038845")


# Independent standards probes. No vendor stylesheet is modified.
MIXES = {
    "oklab": "color-mix(in oklab, red 35%, blue)",
    "linear": "color-mix(in srgb-linear, #126849, #9355ee 61%)",
    "hue": "color-mix(in oklch, oklch(60% .15 350), oklch(60% .15 10))",
    "nested": "color-mix(in srgb, color-mix(in oklab, coral, teal), #204080 30%)",
}


FONTS = {
    "system": ("system-ui, sans-serif", 400),
    "semibold": ("system-ui, sans-serif", 600),
    "explicit": ("Arial, system-ui, sans-serif", 600),
    "fallback": ("ui-sans-serif, system-ui, sans-serif", 600),
}


# CSS, expected width/height, inherited ink. Keep the same markup in both engines.
ROOT_RULE = "html {font: inherit; font-family: Arial; font-size: 125%; color: #102030; --tone: #b2d9fc;}"
BODY_RULE = "body {font-size: 75%; color: #321020; --tone: #bcebdd;}"
DOCUMENTS = {
    "fraction": (ROOT_RULE + "@media only screen and (min-width:319.98px) and (max-width:320.02px)"
                 " { body {font-size:75%;color:#321020} }", (120, 30), (50, 16, 32)),
    "conditional": (ROOT_RULE + "@supports (display:flex) and (color:color-mix(in oklab, red, blue))"
                    " { body {font-size:75%;color:#321020} }", (120, 30), (50, 16, 32)),
    "logical": (ROOT_RULE + ".stage:where(:not([title],.other)) > :is(div.target, .other)"
                " {font-size:75%;color:#321020}", (120, 30), (50, 16, 32)),
    "relation": (ROOT_RULE + ".stage:has(> .target) {font-size:75%;color:#321020}", (120, 30), (50, 16, 32)),
    "layer": (ROOT_RULE + "@layer base, override; @layer base {body{color:#321020;font-size:75%}}"
              "@layer override {body{color:red;color:revert-layer}}", (120, 30), (50, 16, 32)),
    "relative": (ROOT_RULE + BODY_RULE, (120, 30), (50, 16, 32)),
    "reversed": (BODY_RULE + ROOT_RULE, (120, 30), (50, 16, 32)),
    "inherit": (ROOT_RULE + "body {font-size: inherit; color: inherit;}", (120, 40), (16, 32, 48)),
    "override": (ROOT_RULE + BODY_RULE + "body {font-size: 1.5rem; color: #201030;}",
                 (120, 60), (32, 16, 48)),
    "reset": (ROOT_RULE + "body {font-size:initial; --tone:#fff; --tone:inherit; color:unset;}",
              (120, 32), (16, 32, 48)),
    "tokens": (":root {font-family: Arial; font-size: 1.5rem; --source: #b2d9fc; --tone: var(--source);}"
               "body {--source: #fff; font-size: .75em; color: #102030;}", (144, 36), (16, 32, 48)),
}


# Use a descendant selector so the reference harness's body reset cannot
# override the margins. Keep all dimensions integral for exact edge checks.
BOXES = ("html {margin: 8px; padding: 8px; font-size: 20px;}"
         "html body {margin: 1rem; padding: 8px; width: 160px; height: 80px;}")
CANVAS_MEDIA = "html body {margin: 24px; background: #abc;} @media (min-width: 300px) {html {background: #def;}}"
CANVASES = {
    "both": BOXES + "html {background: #def;} body {background: #fca;}",
    "body": BOXES + "body {background: #fca;}",
    "alpha": BOXES + "html {background: transparent;} body {background: #ff000080;}",
    "root": BOXES + ":root {background: #def;}",
    "auto": "html {background: #def;} html body {margin: 32px auto; width: 50%; background: #fca; padding: 8px;}",
    "edges": ("html { margin: 12px; background: #def; border: 4px solid #123; } "
              "html body { margin: 20px; border: 4px solid #456; background: #fca; }"),
    "collapse": ("html {margin: 12px; background: #def;} html body {margin: 24px; background: #fca;} "
                 ".target { margin-top: 32px; }"),
    "percent": "html { height: 100%; background: #def; } html body { height: 60%; margin: 24px; background: #fca; }",
    "media": CANVAS_MEDIA,
    "fluid": ("html {width: 80%; margin: 10px auto; background: #def;} "
              "html body {margin: 20px auto; padding: 4px; width: 50%; background: #fac;}"),
    "narrow": CANVAS_MEDIA,
}


PRIMITIVES = {
    "flow": (".stage {display:flex; flex-direction:column; flex-flow:wrap; place-content:center; "
             "place-items:center; grid-gap:normal 1pc; grid-column-gap:12pt!important; column-gap:0;} "
             ".box {width:1in;height:48px;} .target {width:clamp(80px,calc(1in + 6pt),120px); "
             "height:max(40px,min(48px,64px));outline:3px solid red;outline:0;}"),
    "grid": (".stage {display:grid;grid-template-columns:120px 120px; grid-template-rows:80px; "
             "grid-row-gap:normal;grid-column-gap:1pc;place-content:center;place-items:center start;} "
             ".box,.target {width:80px;height:48px;} .target {place-self:center end;}"),
    "transform": (".stage {display:flex;place-content:center;align-items:center;} "
                  ".target {width:48px;height:64px;transform:translate(4px,0); "
                  "scale:125%;rotate:.25turn;translate:10px -5px;}"),
}


def fixture(name, theme, disabled):
    if name == "Primitives":
        css = PRIMITIVES[theme].encode()
    elif name == "Canvas":
        css = CANVASES[theme].encode()
    elif name == "Document":
        css = DOCUMENTS[theme][0].encode()
    elif name == "Font":
        family, weight = FONTS[theme]
        css = (f".target {{ font-family: {family}; font-weight: {weight}; font-size: 14px; }}"
               ".sample { border: 2px solid #b91c1c; }").encode()
    elif name == "Typography":
        spacing = {"normal": "normal", "spaced": "3px"}[theme]
        css = ('.target { letter-spacing: ' + spacing +
               '; font-feature-settings: "kern" off; font-variation-settings: "wght" 500; }'
               '.sample { border: 2px solid #b91c1c; }').encode()
    elif name == "Mix":
        css = (".target { background-color: " + MIXES[theme] + "; }").encode()
    else:
        sample = RESPONSIVE if name == "Responsive" else SAMPLES[4 if name == "Tailwind" else 5]
        css = (ROOT / sample["file"]).read_bytes()
        if hashlib.sha256(css).hexdigest() != sample["sha256"]:
            raise ValueError("Unexpected CSS digest")
    template = "Daisy" if name == "Boundary" else name
    app = (ROOT / (template + ".rv")).read_text(encoding="utf8")
    app = app.replace('data-theme="light"', f'data-theme="{theme}"')
    if name == "Canvas" and theme == "narrow":
        app = app.replace('width="320px"', 'width="240px"')
    if name == "Responsive":
        app = app.replace('width="640px"', f'width="{theme}px"')
    if disabled:
        app = app.replace("<button ", "<button disabled ")
    folder = OUT / (name + "-" + str(theme) + ("-disabled" if disabled else ""))
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "App.rv").write_text(app, encoding="utf8")
    (folder / "library.css").write_bytes(css)
    return folder, app, css


def fill_bounds(image, fill):
    # Ignore antialiasing, text and shadow pixels when locating the solid surface.
    error = ImageChops.difference(image, Image.new("RGB", image.size, fill))
    channels = error.split()
    peak = ImageChops.lighter(ImageChops.lighter(*channels[:2]), channels[2])
    return peak.point(lambda value: 255 if value <= 3 else 0).getbbox()


def capture(cli, browser, name, theme, disabled):
    folder, app, css = fixture(name, theme, disabled)
    width = theme if name == "Responsive" else 320
    size = (240 if name == "Canvas" and theme == "narrow" else width, 160)
    # Each frame extends the same input sequence on both renderers.
    timeline = {"base": []}
    over = {"pointerMove": [110, 80]}
    away = {"pointerMove": [20, 20]}
    down = {"pointerDown": [110, 80]}
    up = {"pointerUp": [110, 80]}
    if name == "Daisy":
        if not disabled:
            timeline["focus"] = [{"key": "Tab"}]
            timeline["blur"] = [away, {"pointerDown": [20, 20]}, {"pointerUp": [20, 20]}]
        timeline["hover"] = [over]
        timeline["press"] = [down]
        timeline["release"] = [up]
    if name == "Boundary":
        timeline["focus"] = [{"key": "Tab"}]
        timeline["exit"] = [{"key": "Tab"}]
    if name == "Keyboard":
        timeline["first"] = [{"key": "Tab"}]
        timeline["next"] = [{"key": "Tab"}]
    if name == "Theme":
        timeline["dark"] = [over, down, up, away]
        timeline["restored"] = [over, down, up, away]
    actions = []
    for state, events in timeline.items():
        actions.extend(events)
        # Match Playwright animations="disabled" for finite CSS transitions.
        # Motion samples at t=0 and intermediate times have a separate gate.
        if events:
            actions.append({"advanceMs": 1000})
        actions.append({"screenshot": f"native-{state}.png"})
    (folder / "scenario.json").write_text(json.dumps(actions))
    for state in timeline:
        (folder / f"native-{state}.png").unlink(missing_ok=True)
    proc = subprocess.run([cli, "test", "App.rv", "--engine", "native", "--scenario",
                           "scenario.json", "--json"], cwd=folder, capture_output=True, timeout=480)
    (folder / "native.log").write_bytes(proc.stderr)
    (folder / "native.json").write_bytes(proc.stdout)
    if proc.returncode or not json.loads(proc.stdout)["ok"]:
        raise RuntimeError(proc.stdout.decode() + proc.stderr.decode()[-500:])
    if name == "Theme" and json.loads(proc.stdout).get("requiresVm") is not False:
        raise RuntimeError("Theme switching must use the native Rust view")
    if (folder / "library.css").read_bytes() != css:
        raise RuntimeError("Stylesheet changed during native run")
    markup = app.split("<template",1)[1].split(">",1)[1].split("</template>")[0]
    layout = app.split("<style>")[1].split("</style>")[0]
    html = ('<!doctype html><meta charset="utf-8"><link rel="stylesheet" href="library.css">'
            '<style>body{margin:0}body{display:block}' + layout + '</style>' + markup)
    (folder / "reference.html").write_text(html, encoding="utf8")
    page = browser_case.configure(browser.new_page(viewport=dict(width=size[0], height=size[1]), device_scale_factor=1))
    page.goto((folder / "reference.html").as_uri())
    page.evaluate("document.fonts.ready")
    if browser_case.local_warp() and name == "Font" and theme == "explicit":
        browser_case.check_arial_text(page, ".sample")
    native_folder = folder
    if browser_case.local_warp() and name == "Font" and theme in ("system", "semibold", "fallback"):
        native_folder = compare_local_fonts(page, cli, folder, theme)
    results = []
    if name == "Theme":
        # Mirror the fixture's Rust click action in the browser harness.
        page.evaluate("""() => {
            const stage = document.querySelector('.stage');
            stage.dataset.theme = 'light';
            document.querySelector('button').onclick = () => {
                stage.dataset.theme = stage.dataset.theme === 'light' ? 'dark' : 'light';
            };
        }""")
    for state, events in timeline.items():
        for event in events:
            if "key" in event:
                page.keyboard.press(event["key"])
            elif "pointerMove" in event:
                page.mouse.move(*event["pointerMove"])
            elif "pointerDown" in event:
                page.mouse.down()
            elif "pointerUp" in event:
                page.mouse.up()
        path = folder / f"browser-{state}.png"
        page.screenshot(path=path, animations="disabled")
        selector = "button" if name in ("Tailwind", "Responsive") else ".target"
        if state == "next":
            selector = ".next"
        box = page.locator(selector).bounding_box()
        native = Image.open(native_folder / f"native-{state}.png").convert("RGB")
        chrome = Image.open(path).convert("RGB")
        if native.size != size or chrome.size != size:
            raise ValueError("Viewport mismatch")
        diff = ImageChops.difference(native, chrome)
        diff.save(folder / f"diff-{state}.png")
        point = (round(box["x"] + 10), 80)
        base = (5, 5)
        row = dict(case=folder.name + "-" + state, browser_box=box,
                   browser_fill=chrome.getpixel(point), native_fill=native.getpixel(point),
                   browser_bg=chrome.getpixel(base), native_bg=native.getpixel(base),
                   mae=round(sum(ImageStat.Stat(diff).mean) / 3, 3))
        # Focus rings use the fill color and are measured separately.
        focused = state in ("focus", "first", "next")
        if state in ("blur", "exit"):
            row["ring_cleared"] = all(native.getpixel((110, y)) == chrome.getpixel((110, y))
                                      == row["native_bg"] for y in range(56, 60))
        if name == "Keyboard":
            row["native_tabs"] = [native.getpixel((x, 56)) for x in (70, 206)]
            row["browser_tabs"] = [chrome.getpixel((x, 56)) for x in (70, 206)]
        if focused:
            crop = tuple(round(box[k]) for k in ("x", "y"))
            rect = (*crop, crop[0] + round(box["width"]), crop[1] + round(box["height"]))
            row["native_ring"] = [native.getpixel((crop[0] + 30, y)) for y in range(56, 60)]
            row["browser_ring"] = [chrome.getpixel((crop[0] + 30, y)) for y in range(56, 60)]
            native, chrome = native.crop(rect), chrome.crop(rect)
        row["native_bounds"] = fill_bounds(native, row["browser_fill"])
        row["browser_bounds"] = fill_bounds(chrome, row["browser_fill"])
        fill_ok = row["native_fill"] == row["browser_fill"]
        row["live_fill_equal"] = fill_ok
        if browser_case.hosted() and name == "Responsive":
            # Retain exact RGB for both Chrome paint paths, even where
            # out-of-gamut OKLCH lands on different sides of a byte boundary.
            baseline = json.loads((ROOT / "responsive-colors.json").read_bytes())
            expected = baseline["cases"][row["case"]]
            row["computed"] = page.locator(selector).evaluate("e => getComputedStyle(e).backgroundColor")
            row["reference"] = expected
            fill_ok = (list(row["native_fill"]) == expected["desktop"]
                       and list(row["browser_fill"]) == expected["desktop" if browser_case.local_warp() else "hosted"]
                       and row["native_bounds"] == row["browser_bounds"] == tuple(expected["bounds"]))
        row["pass"] = bool(
            row.get("ring_cleared", True)
            and row["native_bounds"] and row["browser_bounds"]
            and row["browser_fill"] != row["browser_bg"]
            and fill_ok
            and row["browser_bg"] == row["native_bg"]
            and max(abs(a-b) for a, b in zip(row["browser_bounds"], row["native_bounds"])) <= 2
            and row["mae"] <= 1.5
        )
        if name == "Keyboard":
            expected = [row["browser_fill"] if state == item else row["browser_bg"]
                        for item in ("first", "next")]
            row["pass"] &= row["native_tabs"] == row["browser_tabs"] == expected
        if focused:
            row["pass"] &= (row["native_ring"] == row["browser_ring"]
                            and row["native_ring"][0] != row["native_bg"])
        if name in ("Canvas", "Primitives"):
            row["pass"] &= row["native_bounds"] == row["browser_bounds"] and diff.getbbox() is None
        if name == "Document":
            _, expected, ink = DOCUMENTS[theme]
            for label, image in (("native", native), ("browser", chrome)):
                bounds = row[label + "_bounds"]
                row[label + "_ink"] = fill_bounds(image, ink)
                row["pass"] &= bool(bounds and (bounds[2]-bounds[0], bounds[3]-bounds[1]) == expected
                                    and row[label + "_ink"])
            if row["pass"]:
                row["pass"] &= max(abs(x-y) for x, y in zip(row["native_ink"], row["browser_ink"])) <= 2
        if name in ("Typography", "Font"):
            for label, image in (("native", native), ("browser", chrome)):
                row[label + "_border"] = fill_bounds(image, (185, 28, 28))
                row[label + "_glyphs"] = image.convert("L").point(lambda n: 255 if n < 60 else 0).getbbox()
            row["pass"] &= bool(row["native_border"] and row["native_border"] == row["browser_border"]
                                and row["native_glyphs"] and row["browser_glyphs"]
                                and max(abs(x-y) for x, y in zip(row["native_glyphs"], row["browser_glyphs"])) <= 2)
        results.append(row)
        print(row, flush=True)
    page.close()
    return results


def compare_local_fonts(page, cli, folder, theme):
    # Keep both unmodified frames. Check the Rust mapping with an explicit
    # second native render before normalizing the browser's system UI font.
    session = page.context.new_cdp_session(page)
    session.send("DOM.enable")
    session.send("CSS.enable")
    root = session.send("DOM.getDocument")["root"]["nodeId"]
    node = session.send("DOM.querySelector", {"nodeId": root, "selector": ".sample"})["nodeId"]

    def families():
        return {font["familyName"] for font in
                session.send("CSS.getPlatformFontsForNode", {"nodeId": node})["fonts"]}

    original = families()
    expected = {"Segoe UI" if FONTS[theme][1] == 400 else "Segoe UI Semibold"}
    if original not in ({"Microsoft YaHei UI"}, expected):
        raise RuntimeError(f"Unexpected system-ui font: {original}")
    raw = folder / "browser-system.png"
    page.screenshot(path=raw, animations="disabled")
    explicit = folder / "explicit"
    explicit.mkdir(exist_ok=True)
    for file in ("App.rv", "scenario.json"):
        shutil.copyfile(folder / file, explicit / file)
    css = (folder / "library.css").read_text(encoding="utf8")
    family = FONTS[theme][0]
    if css.count(family) != 1:
        raise RuntimeError("Missing system-ui font fixture")
    (explicit / "library.css").write_text(css.replace(family, '"Segoe UI"'), encoding="utf8")
    frame = explicit / "native-base.png"
    frame.unlink(missing_ok=True)
    subprocess.run([cli, "test", "App.rv", "--engine", "native", "--scenario", "scenario.json",
                    "--json"], cwd=explicit, check=True, capture_output=True, timeout=480)
    native = Image.open(folder / "native-base.png").convert("RGB")
    if frame.read_bytes() != (folder / "native-base.png").read_bytes():
        raise RuntimeError("Native system-ui differs from explicit Segoe UI")
    diff = ImageChops.difference(native, Image.open(raw).convert("RGB"))
    print("system-ui", theme, original, "raw RGB delta bounds", diff.getbbox())
    page.locator(".target").evaluate('el => el.style.fontFamily = "Segoe UI"')
    page.evaluate("document.fonts.ready")
    if families() != expected:
        raise RuntimeError("Expected Segoe UI in normalized comparison")
    return explicit


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path)
    parser.add_argument("--font-preflight", action="store_true")
    args = parser.parse_args()
    if args.font_preflight:
        browser_case.check_arial_files()
        with sync_playwright() as pw:
            browser = pw.chromium.launch(executable_path=args.browser)
            for theme in FONTS:
                rows = capture(args.cli.resolve(), browser, "Font", theme, False)
                if not rows or not all(row["pass"] for row in rows):
                    raise SystemExit(f"Font preflight failed: {theme}")
            browser.close()
        return
    rows = []
    OUT.mkdir(parents=True, exist_ok=True)
    # Never leave an older green summary visible after an interrupted run.
    (OUT / "summary.json").unlink(missing_ok=True)
    (OUT / "comparison.png").unlink(missing_ok=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        for case in [("Tailwind", "light", False), ("Daisy", "light", False),
                     ("Daisy", "dark", False), ("Daisy", "light", True),
                     ("Badge", "light", False), ("Badge", "dark", False),
                     ("Theme", "live", False), ("Keyboard", "light", False),
                     *(("Responsive", width, False) for width in WIDTHS),
                     ("Boundary", "light", False), ("Typography", "normal", False),
                     ("Typography", "spaced", False), *(("Font", key, False) for key in FONTS),
                     *(("Primitives", key, False) for key in PRIMITIVES),
                     *(("Canvas", key, False) for key in CANVASES),
                     *(("Document", key, False) for key in DOCUMENTS),
                     *(("Mix", space, False) for space in MIXES)]:
            rows.extend(capture(args.cli.resolve(), browser, *case))
        browser.close()
    (OUT / "summary.json").write_text(json.dumps(rows, indent=2))
    report = Image.new("RGB", (900, 44 + len(rows) * 88), "#f1f5f9")
    draw = ImageDraw.Draw(report)
    for x, title in [(16, "Case"), (204, "Chromium"), (444, "Ruvis"), (684, "Absolute difference")]:
        draw.text((x, 16), title, fill="#0f172a", font_size=15)
    for index, row in enumerate(rows):
        name, state = row["case"].rsplit("-", 1)
        y = 44 + index * 88
        draw.text((16, y + 22), row["case"], fill="#0f172a", font_size=13)
        status = "PASS" if row["pass"] else "FAIL"
        draw.text((16, y + 44), f'{status}    MAE {row["mae"]:.3f}',
                  fill="#475569" if row["pass"] else "#b42318", font_size=12)
        for col, engine in enumerate(("browser", "native", "diff")):
            with Image.open(OUT / name / f"{engine}-{state}.png") as frame:
                middle = frame.width // 2
                if name.startswith("Keyboard"):
                    panel = frame.crop((24, 36, 296, 124)).resize((208, 67))
                else:
                    panel = frame.crop((middle - 104, 42, middle + 104, 118))
                report.paste(panel, (188 + col * 240, y))
    report.save(OUT / "comparison.png")
    failed = [row["case"] for row in rows if not row["pass"]]
    fills = {row["case"]: row["native_fill"] for row in rows}
    for theme in ("light", "dark", "light-disabled"):
        case = "Daisy-" + theme
        changed = fills[case + "-base"] != fills[case + "-hover"]
        if changed == theme.endswith("disabled"):
            failed.append(case + " interaction")
    if fills["Daisy-light-base"] == fills["Daisy-dark-base"]:
        failed.append("theme change")
    for theme in ("light", "dark", "light-disabled"):
        case = "Daisy-" + theme
        changed = fills[case + "-press"] != fills[case + "-hover"]
        if changed == theme.endswith("disabled") or fills[case + "-release"] != fills[case + "-hover"]:
            failed.append(case + " press/release")
    for state, theme in [("base", "light"), ("dark", "dark"), ("restored", "light")]:
        if fills["Theme-live-" + state] != fills[f"Daisy-{theme}-base"]:
            failed.append("live theme " + state)
    sizes = {row["case"]: row["native_bounds"] for row in rows}
    for width in WIDTHS[1::2]:
        before, after = [f"Responsive-{w}-base" for w in (width-1, width)]
        if fills[after] == fills[before]:
            failed.append(f"breakpoint {width} color")
        if sizes[before] and sizes[after]:
            left, right = (sizes[k][2] - sizes[k][0] for k in (before, after))
            if abs(right - left - 32) > 2:
                failed.append(f"breakpoint {width} padding")
    text = [row for row in rows if row["case"].startswith("Typography-")]
    for engine in ("native", "browser"):
        boxes = [row[engine + "_glyphs"] for row in text]
        if all(boxes) and boxes[1][2] - boxes[1][0] <= boxes[0][2] - boxes[0][0]:
            failed.append(engine + " letter spacing")
    if failed:
        raise SystemExit("Visual regressions: " + ", ".join(failed))


if __name__ == "__main__":
    main()
