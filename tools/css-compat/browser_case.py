"""One browser per invocation, with a new storage and document context per case."""
from contextlib import contextmanager
import os

PROFILE = "windows-warp-v1"


def hosted():
    value = os.environ.get("RUVUE_VISUAL_PROFILE")
    if not value:
        return False
    if value != PROFILE or os.environ.get("GITHUB_ACTIONS") != "true":
        raise RuntimeError("Unknown or misplaced visual profile")
    return True


def configure(page):
    if hosted():
        cdp = page.context.new_cdp_session(page)
        cdp.send("Page.setFontFamilies", {"fontFamilies": {"sansSerif": "Calibri", "standard": "Calibri"}})
    return page


def launch(pw, path):
    if not hosted():
        return pw.chromium.launch(executable_path=path)
    browser = pw.chromium.launch(executable_path=path, args=[
        "--enable-gpu", "--ignore-gpu-blocklist", "--enable-gpu-rasterization",
        "--use-gl=angle", "--use-angle=d3d11-warp", "--disable-features=SkiaGraphite"])
    session = browser.new_browser_cdp_session()
    gpu = session.send("SystemInfo.getInfo")["gpu"]
    renderer = gpu["auxAttributes"]["glRenderer"]
    raster = gpu["featureStatus"]["rasterization"]
    session.detach()
    print(PROFILE, browser.version, renderer, raster, flush=True)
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
