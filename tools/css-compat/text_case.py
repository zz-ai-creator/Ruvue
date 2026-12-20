"""Compare CSS text transforms to literal reference glyphs on both native hosts."""
import json
from pathlib import Path
from native_hosts import NativeHosts
import sys

from PIL import Image, ImageChops

out = Path(__file__).resolve().parents[2] / "target/css-text-case"
out.mkdir(exist_ok=True, parents=True)
(out / "steps.json").write_text('[{"screenshot":"actual.png"}]', encoding="utf8")
template = """<template>
<window width="320px" height="160px">
  <div class="box"><text class="sample">CONTENT</text></div>
</window></template>
<script lang="rust">type State=();</script>
<style>
.box {display:flex;width:320px;height:160px;background-color:white;text-transform:CASE}
.sample {font-family:Arial;font-size:22px;color:black;font-kerning:none;
         font-variant-numeric:tabular-nums;font-variant-ligatures:no-common-ligatures;}
</style>"""
hosts = NativeHosts()
for host in ("required", "off"):
    def render(content, case):
        (out / "App.rv").write_text(template.replace("CONTENT", content).replace("CASE", case), encoding="utf8")
        path = out / "actual.png"
        path.unlink(missing_ok=True)
        run = hosts.run(Path(sys.argv[1]).resolve(), out, host)
        if run.returncode or not json.loads(run.stdout)["ok"]:
            raise RuntimeError((run.stdout + run.stderr)[:1500])
        return Image.open(path).convert("RGB")

    source = "Hello world 123"
    original = render(source, "none")
    for mode, text in [("uppercase", "HELLO WORLD 123"), ("lowercase", "hello world 123"),
                       ("capitalize", "Hello World 123")]:
        reference = render(text, "none")
        actual = render(source, mode)
        assert ImageChops.difference(original, reference).getbbox(), mode
        assert ImageChops.difference(reference, actual).getbbox() is None, mode
        print(host, mode, "matches literal text")
