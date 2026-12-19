"""Compare native motion frames across real development and compiled hosts."""
import io
import json
import os
from pathlib import Path
import subprocess
import sys
from PIL import Image
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[2]
os.chdir(root)
cli = Path(sys.argv[1]).resolve()
out = root / "target/motion-validation"
out.mkdir(exist_ok=True, parents=True)
source = Path("examples/motion/App.rv").read_text()
vectors = json.loads(Path("tools/motion/vectors.json").read_text())
times = sorted({0, 100, 200, *(n // 1000000 for case in vectors["cases"] for n, _ in case["samples"])})
# Capture real composited pixels as well as testing the original native
# rounding contract. Keep separate cross-host image baselines for each mode.
chrome = {}
with sync_playwright() as pw:
    browser = pw.chromium.launch(channel="chrome")
    page = browser.new_page(viewport={"width": 320, "height": 240})
    session = page.context.new_cdp_session(page)
    session.send("Animation.enable")
    session.send("Animation.setPlaybackRate", {"playbackRate": 0})
    css = source.split("<style", 1)[1].split(">", 1)[1].split("</style>")[0]
    page.set_content("<style>body{margin:0}" + css + "</style><main class=stage>" +
                     "".join(f'<div class="{k}"></div>' for k in
                             ("rotor", "pulse", "fade", "zoom", "slide")) + "</main>")
    for ms in times:
        page.evaluate("""async t => {
            const tracks = document.getAnimations()
            for (const a of tracks) a.pause()
            await Promise.all(tracks.map(a => a.ready))
            for (const a of tracks) a.currentTime = t
        }""", ms)
        frames = [page.screenshot() for _ in range(5)]
        assert len(set(frames)) == 1
        (out / f"chrome-{ms}.png").write_bytes(frames[0])
        chrome[ms] = Image.open(io.BytesIO(frames[0])).convert("RGB")
    browser.close()

reference = {}
for engine, lang, mode in [
    ("native", "rust", "auto"), ("quickjs", "ts", "required"),
    ("quickjs", "js", "off"), ("v8", "js", "required"), ("v8", "ts", "off")
]:
    name = f"{engine}-{lang}-{mode}"
    entry = Path("examples/motion/App.rv")
    if lang != "rust":
        entry = out / f"{name}.rv"
        entry.write_text(f"""<script setup lang="{lang}">
const active = ref(false)
function toggle() {{ active.value = !active.value }}
</script>""" + source.split("</script>", 1)[1])
    for opacity_mode in ("native", "css"):
        name = f"{engine}-{lang}-{mode}-{opacity_mode}"
        env = dict(os.environ, RUVUE_DEV_HOST=mode)
        env.pop("RUVUE_ANIMATED_OPACITY", None)
        if opacity_mode == "native":
            env["RUVUE_ANIMATED_OPACITY"] = "native"
        steps = [{"click": "Reverse"}]
        last = 0
        for ms in times:
            if ms:
                steps.append({"advanceMs": ms-last})
            steps.append({"screenshot": str(out / f"{name}-{ms}.png")})
            if ms == 80:
                steps.append({"click": "Reverse"})
            last = ms
        scenario = out / f"{name}-steps.json"
        scenario.write_text(json.dumps(steps))
        run = subprocess.run([cli, "test", entry, "--engine", engine, "--scenario", scenario, "--json"],
                             env=env, capture_output=True)
        (out / f"{name}.json").write_bytes(run.stdout)
        if run.returncode:
            raise RuntimeError((run.stderr + run.stdout).decode(errors="replace")[:2500])
        for ms in times:
            image = Image.open(out / f"{name}-{ms}.png").convert("RGB")
            assert image.tobytes() == reference.setdefault((opacity_mode, ms), image.tobytes()), (name, ms)
            for case in vectors["cases"]:
                for ns, value in case["samples"]:
                    if ms*1000000 != ns:
                        continue
                    def left(y):
                        return next(x for x in range(image.width) if image.getpixel((x, y))[0] < 255)
                    kind = case["name"]
                    if kind == "reverse":
                        assert left(172) == 16 + value
                    if kind == "rotate":
                        assert left(28) == (24 if value == 90 else 16)
                    if kind in ("opacity", "pulse", "scale-opacity"):
                        if isinstance(value, list):
                            assert left(136) == round(36 - 20 * value[0])
                            value = value[1]
                        y = {"opacity": 100, "pulse": 64, "scale-opacity": 136}[kind]
                        if opacity_mode == "native":
                            assert image.getpixel((36, y))[0] == 255-round(255*value)
                        else:
                            actual = image.getpixel((36, y))
                            expected = chrome[ms].getpixel((36, y))
                            assert actual == expected, (name, ms, y, actual, expected)
        print(name, len(times), "passed", flush=True)
