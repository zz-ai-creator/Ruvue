"""Exercise native font ownership and pixel restoration in both generated hosts."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from PIL import Image, ImageChops

root = Path(__file__).resolve().parents[2]
font = root / "vendor/ruvis/tools/settings/InterVariable.ttf"
if hashlib.sha256(font.read_bytes()).hexdigest() != "4989b125924991b90d05b2d16e0e388c48f7d5bb8b30539bbf9c755278d0ccaf":
    raise RuntimeError("Unexpected Inter fixture")
entry = Path(__file__).with_name("DocumentFonts.rv").resolve()
env = dict(os.environ, RUVUE_TEST_FONT=str(font), RUVUE_DEV_ROOT=str(root))
env.pop("RUVUE_DEV_HOST", None)
outputs = []
(root / "target").mkdir(exist_ok=True)
with tempfile.TemporaryDirectory(dir=root / "target") as tmp:
    for mode, flags in [("rust-view", []), ("static-rust", ["--release"])]:
        steps = json.loads(entry.with_name("documentfonts.json").read_bytes())
        paths = []
        for step in steps:
            if "screenshot" in step:
                path = Path(tmp) / (mode + "-" + Path(step["screenshot"]).name)
                step["screenshot"] = path.relative_to(root).as_posix()
                paths.append(path)
        scenario = Path(tmp) / "steps.json"
        scenario.write_text(json.dumps(steps), encoding="utf8")
        cmd = [str(Path(sys.argv[1]).resolve()), "test", str(entry), "--scenario", str(scenario),
               "--scale", "1", "--json", *flags]
        if sys.argv[2] != "crates.io":
            cmd.extend(["--ruvis-path", str(Path(sys.argv[2]).resolve())])
        p = subprocess.run(cmd, cwd=root, env=env, stdout=subprocess.PIPE, timeout=1200)
        report = json.loads(p.stdout)
        if p.returncode or not report["ok"] or report["execution"] != mode:
            raise RuntimeError(str(report)[-3000:])
        frames = []
        for path in paths:
            with Image.open(path) as image:
                if image.size != (480, 180):
                    raise RuntimeError(image.size)
                frames.append(image.convert("RGB").crop((0, 0, 460, 50)))
        before, after, restored = frames
        change = ImageChops.difference(before, after).getbbox()
        if not change or ImageChops.difference(before, restored).getbbox():
            raise RuntimeError(f"{mode} failed font replacement or restoration")
        outputs.append([frame.tobytes() for frame in frames])
        print(mode, change, "restored pixel for pixel")
if outputs[0] != outputs[1]:
    raise RuntimeError("Delivery paths disagree on text pixels")
