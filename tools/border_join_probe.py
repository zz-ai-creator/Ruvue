"""Report Chrome border join coverage by position and rasterizer. No acceptance overrides."""
import hashlib
import io
import json
from collections import Counter
from pathlib import Path
from time import time_ns

from PIL import Image
from playwright.sync_api import sync_playwright

OUT = Path(__file__).resolve().parents[1] / "target" / "border-joins" / str(time_ns())
POSITIONS = (16, 128, 240, 352)


def capture(browser, mode, width, scale):
    page = browser.new_page(viewport=dict(width=448, height=120), device_scale_factor=scale)
    page.screenshot()
    cdp = browser.new_browser_cdp_session()
    events, done = [], []
    cdp.on("Tracing.dataCollected", lambda e: events.extend(e["value"]))
    cdp.on("Tracing.tracingComplete", lambda _: done.append(True))
    cdp.send("Tracing.start", dict(categories="-*,skia,disabled-by-default-skia,disabled-by-default-skia.gpu"))
    page.set_content(f"""<!doctype html><style>
    div {{ position:absolute; top:16px; width:64px; height:64px; box-sizing:border-box;
            border:{width}px solid; border-color:red green blue magenta }}
    </style>""" + "".join(f'<div style="left:{x}px"></div>' for x in POSITIONS))
    page.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))")
    frames = [page.screenshot() for _ in range(5)]
    cdp.send("Tracing.end")
    for _ in range(200):
        if done:
            break
        page.wait_for_timeout(50)
    page.close()
    cdp.detach()
    if not done:
        raise RuntimeError("Missing Chrome trace")
    counts = Counter(e.get("name") for e in events if e.get("ph") in ("X", "B"))
    stem = f"{mode}-{width}-{scale}"
    hashes = []
    for i, frame in enumerate(frames):
        (OUT / f"{stem}-{i}.png").write_bytes(frame)
        hashes.append(hashlib.sha256(frame).hexdigest())
    img = Image.open(io.BytesIO(frames[0])).convert("RGB")
    lines = [[img.getpixel(((x+64)*scale-i-1, 80*scale-i-1)) for i in range(width*scale)]
             for x in POSITIONS]
    return dict(name=stem, hashes=hashes, stable=len(set(hashes)) == 1,
                positions=POSITIONS, bottomRight=lines, operations=counts)


def main():
    OUT.mkdir(parents=True)
    results = {}
    with sync_playwright() as pw:
        for mode, flags in [("default", []), ("software", ["--disable-gpu"])]:
            browser = pw.chromium.launch(channel="chrome", args=flags)
            gpu = browser.new_browser_cdp_session().send("SystemInfo.getInfo")["gpu"]
            cases = [capture(browser, mode, w, s) for w in (3, 4, 5) for s in (1, 2)]
            results[mode] = dict(browser=browser.version, gpu=gpu["auxAttributes"], cases=cases)
            browser.close()
    report = OUT / "report.json"
    report.write_text(json.dumps(results, indent=2), encoding="utf8")
    print(report)
    if not all(c["stable"] for group in results.values() for c in group["cases"]):
        raise SystemExit("Unstable Chrome reference")


if __name__ == "__main__":
    main()
