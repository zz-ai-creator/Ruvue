"""One browser per invocation, with a new storage and document context per case."""
from contextlib import contextmanager
import json
import os
from pathlib import Path

PROFILE = "windows-warp-v1"
# Set only by the batch reader after verifying the complete local reference.
offline_verified = False


def hosted():
    value = os.environ.get("RUVUE_VISUAL_PROFILE")
    if not value:
        return False
    if value != PROFILE or (os.environ.get("GITHUB_ACTIONS") != "true" and
                            (os.name != "nt" or not (offline_verified or os.environ.get("RUVUE_BROWSER")))):
        raise RuntimeError("Unknown or misplaced visual profile")
    return True


def local_warp():
    return (hosted() and os.environ.get("GITHUB_ACTIONS") != "true"
            and os.environ.get("RUVUE_LOCAL_WARP") == "10.0.19041.5794")


def configure(page):
    if hosted() and os.environ.get("GITHUB_ACTIONS") == "true":
        cdp = page.context.new_cdp_session(page)
        cdp.send("Page.setFontFamilies", {"fontFamilies": {"sansSerif": "Calibri", "standard": "Calibri"}})
    elif hosted():
        cdp = page.context.new_cdp_session(page)
        families = {"sansSerif": "Calibri", "standard": "Calibri"}
        # Chinese Windows can select a script-specific default for Latin runs.
        cdp.send("Page.setFontFamilies", {"fontFamilies": families, "forScripts": [
            {"script": script, "fontFamilies": families} for script in ("Hans", "Hant", "Latn")
        ]})
    return page


def launch(pw, path):
    if not hosted():
        return pw.chromium.launch(executable_path=path)
    browser = pw.chromium.launch(executable_path=path, args=[
        "--enable-gpu", "--ignore-gpu-blocklist", "--enable-gpu-rasterization",
        "--use-gl=angle", "--use-angle=d3d11-warp", "--disable-features=SkiaGraphite"])
    if os.environ.get("GITHUB_ACTIONS") != "true":
        expected = json.loads(Path(__file__).with_name("native-goldens.json").read_bytes())
        if browser.version != expected["chromeVersion"] or expected["profile"] != PROFILE:
            browser.close()
            raise RuntimeError("Local WARP requires the frozen Chrome version and profile")
    session = browser.new_browser_cdp_session()
    gpu = session.send("SystemInfo.getInfo")["gpu"]
    renderer = gpu["auxAttributes"]["glRenderer"]
    raster = gpu["featureStatus"]["rasterization"]
    session.detach()
    print(PROFILE, browser.version, renderer, raster, flush=True)
    if local_warp() and "D3D11-10.0.19041.5794)" not in renderer:
        raise RuntimeError("Unexpected local WARP driver")
    if "Microsoft Basic Render Driver" not in renderer or not raster.startswith("enabled"):
        raise RuntimeError("Chrome failed to initialize WARP rasterization")
    probe = configure(browser.new_page())
    try:
        probe.set_content('<p style="font-family:sans-serif">Abc</p>')
        probe.evaluate("document.fonts.ready")
        cdp = probe.context.new_cdp_session(probe)
        cdp.send("DOM.enable")
        cdp.send("CSS.enable")
        root = cdp.send("DOM.getDocument")["root"]["nodeId"]
        node = cdp.send("DOM.querySelector", {"nodeId":root, "selector":"p"})["nodeId"]
        fonts = cdp.send("CSS.getPlatformFontsForNode", {"nodeId":node})["fonts"]
        if not fonts or {f["familyName"] for f in fonts} != {"Calibri"}:
            raise RuntimeError(f"Unexpected document font {fonts}")
    finally:
        probe.close()
    return browser


@contextmanager
def chrome(path, *, raster=False):
    if path is None:
        yield None
        return
    from playwright.sync_api import sync_playwright
    with sync_playwright() as pw:
        browser = launch(pw, path) if raster else pw.chromium.launch(executable_path=path)
        try:
            yield browser
        finally:
            browser.close()


@contextmanager
def page_for(browser, width, height):
    context = browser.new_context(viewport={"width": width, "height": height}, device_scale_factor=1)
    try:
        yield configure(context.new_page())
    finally:
        context.close()


def check_arial_files():
    from hashlib import sha256
    from PIL import ImageFont
    for file, style in (("arial.ttf", "Regular"), ("arialbd.ttf", "Bold")):
        path = Path(os.environ["WINDIR"]) / "Fonts" / file
        face = ImageFont.truetype(str(path), 16)
        if face.getname() != ("Arial", style):
            raise RuntimeError(f"Unexpected Arial face: {face.getname()}")
        print(file, sha256(path.read_bytes()).hexdigest(), flush=True)


def check_arial_text(page, selector):
    from PIL import ImageFont
    faces = {}
    session = page.context.new_cdp_session(page)
    try:
        session.send("DOM.enable")
        session.send("CSS.enable")
        root = session.send("DOM.getDocument")["root"]["nodeId"]
        nodes = session.send("DOM.querySelectorAll", {"nodeId": root, "selector": selector})["nodeIds"]
        styles = page.locator(selector).evaluate_all(
            "xs => xs.map(x => [getComputedStyle(x).fontWeight, x.innerText.trim()])")
        if not nodes or len(styles) != len(nodes):
            raise RuntimeError(f"Missing font probe: {selector}")
        for node, (weight, text) in zip(nodes, styles):
            fonts = session.send("CSS.getPlatformFontsForNode", {"nodeId": node})["fonts"]
            expected = "Arial-BoldMT" if int(weight) >= 600 else "ArialMT"
            if expected not in faces:
                file = "arialbd.ttf" if expected == "Arial-BoldMT" else "arial.ttf"
                faces[expected] = ImageFont.truetype(str(Path(os.environ["WINDIR"]) / "Fonts" / file), 32)
            face = faces[expected]
            missing = bytes(face.getmask(chr(0x10ffff)))
            if any(bytes(face.getmask(ch)) in (b"", missing) for ch in set(text) if not ch.isspace()):
                raise RuntimeError(f"Missing Arial glyph in {text}")
            if (not text or len(fonts) != 1 or fonts[0]["familyName"] != "Arial"
                    or fonts[0]["postScriptName"] != expected or fonts[0]["glyphCount"] <= 0):
                raise RuntimeError(f"Unexpected face for {text}: expected {expected}, got {fonts}")
    finally:
        session.detach()
