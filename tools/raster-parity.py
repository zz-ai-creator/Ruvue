"""Preserve all Chrome frames and compare complete, unmodified RGB rasters."""
import argparse
import importlib.util
import json
from pathlib import Path
import subprocess
import xml.etree.ElementTree as ET

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

spec = importlib.util.spec_from_file_location("css_parity", Path(__file__).with_name("css-parity.py"))
css = importlib.util.module_from_spec(spec)
spec.loader.exec_module(css)


def environment(browser):
    session = browser.new_browser_cdp_session()
    gpu = session.send("SystemInfo.getInfo")["gpu"]
    session.detach()
    return dict(version=browser.version, features=gpu["featureStatus"],
                renderer=gpu["auxAttributes"].get("glRenderer"),
                backend=gpu["auxAttributes"].get("skiaBackendType"))


def text_info(page):
    session = page.context.new_cdp_session(page)
    session.send("DOM.enable")
    session.send("CSS.enable")
    node = session.send("DOM.getDocument")["root"]["nodeId"]
    nodes = session.send("DOM.querySelectorAll", {"nodeId": node, "selector": "span"})["nodeIds"]
    fonts = [session.send("CSS.getPlatformFontsForNode", {"nodeId": n})["fonts"] for n in nodes]
    session.detach()
    lines = page.locator("span").evaluate_all("""nodes => nodes.map(node => {
        const range = document.createRange();
        range.selectNodeContents(node);
        return [...range.getClientRects()].map(({x,y,width,height}) => [x,y,width,height]);
    })""")
    return dict(fonts=fonts, lines=lines)


def compare(folder, native):
    results = []
    with Image.open(native) as image:
        actual = image.convert("RGB")
    for i in range(5):
        with Image.open(folder / f"{i}.png") as image:
            expected = image.convert("RGB")
        if expected.size != actual.size:
            raise ValueError(f"Size mismatch {expected.size} vs {actual.size}")
        diff = ImageChops.difference(expected, actual)
        diff.save(folder / f"diff-{i}.png")
        count = css.changed_pixels(diff)
        results.append(dict(frame=i, differentPixels=count, bounds=diff.getbbox(),
                            peak=[hi for _, hi in diff.getextrema()]))
    return results


def capture(browser, cli, name, scale):
    source = css.SOURCE.with_name(name + ".ruvue")
    root = ET.fromstring("<root>" + source.read_text(encoding="utf8").replace("<style scoped>", "<style>") + "</root>")
    window = root.find("template/window")
    viewport = {k: int(window.attrib.pop(k).removesuffix("px")) for k in ("width", "height")}
    window.tag = "main"
    for node in window.iter("text"):
        node.tag = "span"
    page = browser.new_page(viewport=viewport, device_scale_factor=scale)
    prefix = css.EVIDENCE / f"{name}-{scale}"
    states = {"rest": (2, 2)}
    if name == "Edges":
        states.update(horizontal=(88, 70), vertical=(182, 88), clipped=(88, 88))
    steps, records = [], []
    try:
        page.set_content("<!doctype html><style>*{box-sizing:border-box}body{margin:0}main{width:100vw;height:100vh}"
                         + root.find("style").text + "</style>" + ET.tostring(window, encoding="unicode", method="html"))
        for state, point in states.items():
            folder = Path(f"{prefix}-{state}")
            page.mouse.move(*point)
            css.reference(page, folder.with_suffix(".png"))
            records.append(dict(name=name, scale=scale, state=state, directory=folder.name, **text_info(page)))
            steps.extend([{"pointerMove": list(point)}, {"screenshot": str(folder / "native.png")}])
    finally:
        page.close()
    scenario = prefix.with_suffix(".json")
    scenario.write_text(json.dumps(steps), encoding="utf8")
    proc = subprocess.run([cli, "test", source, "--backend", "ruvis", "--scale", str(scale),
                           "--scenario", scenario, "--json"], capture_output=True, encoding="utf8", timeout=300)
    if proc.returncode or not json.loads(proc.stdout)["ok"]:
        raise RuntimeError(proc.stdout or proc.stderr)
    for record in records:
        folder = css.EVIDENCE / record["directory"]
        record["frames"] = compare(folder, folder / "native.png")
        print(record["directory"], record["frames"][0], flush=True)
    return records


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", default="ruvue")
    parser.add_argument("--channel", default="chrome")
    parser.add_argument("--software-diagnostic", action="store_true",
                        help="Probe software rasterization separately from the default Chrome gate")
    args = parser.parse_args()
    css.EVIDENCE.mkdir(parents=True)
    print(css.EVIDENCE, flush=True)
    report = css.EVIDENCE / "raster.json"
    with sync_playwright() as pw:
        flags = ["--disable-gpu", "--disable-gpu-rasterization"] if args.software_diagnostic else []
        browser = pw.chromium.launch(channel=args.channel, args=flags)
        data = dict(status="incomplete", softwareDiagnostic=args.software_diagnostic, chrome=environment(browser), cases=[])
        report.write_text(json.dumps(data, indent=2), encoding="utf8")
        for scale in (1, 2):
            for name in ("Edges", "Rounded", "Baseline", "FloatText"):
                data["cases"].extend(capture(browser, args.cli, name, scale))
                report.write_text(json.dumps(data, indent=2), encoding="utf8")
        browser.close()
    failed = any(f["differentPixels"] for c in data["cases"] for f in c["frames"])
    data["status"] = "failed" if failed else "passed"
    report.write_text(json.dumps(data, indent=2), encoding="utf8")
    if failed:
        raise SystemExit("Full-frame RGB mismatch")


if __name__ == "__main__":
    main()
