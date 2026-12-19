"""Compare native motion frames across real development and compiled hosts."""
import json
import os
from pathlib import Path
import subprocess
import sys
from PIL import Image

root = Path(__file__).resolve().parents[2]
os.chdir(root)
cli = Path(sys.argv[1]).resolve()
out = root / "target/motion-validation"
out.mkdir(exist_ok=True, parents=True)
source = Path("examples/motion/App.rv").read_text()
vectors = json.loads(Path("tools/motion/vectors.json").read_text())
times = sorted({0, 100, 200, *(n // 1000000 for case in vectors["cases"] for n, _ in case["samples"])})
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
                         env=dict(os.environ, RUVUE_DEV_HOST=mode), capture_output=True)
    (out / f"{name}.json").write_bytes(run.stdout)
    if run.returncode:
        raise RuntimeError((run.stderr + run.stdout).decode(errors="replace")[:2500])
    for ms in times:
        image = Image.open(out / f"{name}-{ms}.png").convert("RGB")
        assert image.tobytes() == reference.setdefault(ms, image.tobytes()), (name, ms)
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
                    assert image.getpixel((36, y))[0] == 255-round(255*value)
    print(name, len(times), "passed", flush=True)
