"""Conformance of package asset URLs in the view and static hosts."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from PIL import Image

root = Path(__file__).resolve().parents[2]
cli = Path(sys.argv[1]).resolve()
renderer = [] if sys.argv[2] == "crates.io" else ["--ruvis-path", str(Path(sys.argv[2]).resolve())]
env = dict(os.environ, RUVUE_DEV_ROOT=str(root))
env.pop("RUVUE_DEV_HOST", None)
(root / "target").mkdir(exist_ok=True)
with tempfile.TemporaryDirectory(dir=root / "target") as tmp:
    app = Path(tmp)
    (app / "src").mkdir()
    (app / "src/lib.rs").touch()
    (app / "media").mkdir()
    (app / "media/a b.svg").write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><rect width="20" height="20" fill="#ff0033"/></svg>', encoding="utf8")
    (app / "src/App.rv").write_text("""<script lang="rust">
#[derive(Default)]
struct State {}
</script>
<template><window width="180px" height="120px">
<img src="asset:///a%20b.svg" alt="First" width="20px" height="20px"/>
<img src="/assets/a%20b.svg" alt="Second" width="20px" height="20px"/>
</window></template>""", encoding="utf8")
    frames = []
    for mode in ("copy", "embed"):
        (app / "Cargo.toml").write_text(f"""[workspace]
[package]
name = "display-resources"
version = "0.1.0"
edition = "2024"
[package.metadata.ruvue]
entry = "src/App.rv"
[package.metadata.ruvue.assets]
root = "media"
mode = "{mode}"
""",encoding="utf8")
        for delivery, flags in [("rust-view", []), ("static-rust", ["--release"])]:
            name = f"{mode}-{delivery}.png"
            (app / "steps.json").write_text(json.dumps([{"screenshot": name}]),encoding="utf8")
            p = subprocess.run([cli, "test", "--scenario", "steps.json", "--scale", "1", "--json", *renderer, *flags],
                               cwd=app,env=env,stdout=subprocess.PIPE,timeout=1200)
            report = json.loads(p.stdout)
            if p.returncode or not report["ok"] or report["execution"] != delivery:
                raise RuntimeError(str(report)[-3000:])
            with Image.open(app / name) as im:
                frame = im.convert("RGB")
                if sum(n for n,c in frame.getcolors(100000) if c == (255,0,51)) < 700:
                    raise RuntimeError("Expected both SVG images")
                frames.append(frame.tobytes())
            print(mode, delivery, "both images rendered", flush=True)
    if any(frame != frames[0] for frame in frames):
        raise RuntimeError("Package modes or delivery paths differ")
