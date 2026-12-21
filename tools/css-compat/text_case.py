"""Compare CSS text transforms to literal reference glyphs on both native hosts."""
import json
from pathlib import Path
from native_hosts import NativeHosts, rust_fixture
import sys

from PIL import Image, ImageChops

out = Path(__file__).resolve().parents[2] / "target/css-text-case"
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
    def render(slot, content, case):
        fixture = rust_fixture(out, host, slot)
        (fixture / "steps.json").write_text('[{"screenshot":"actual.png"}]', encoding="utf8")
        (fixture / "App.rv").write_text(template.replace("CONTENT", content).replace("CASE", case), encoding="utf8")
        path = fixture / "actual.png"
        path.unlink(missing_ok=True)
        run = hosts.run(Path(sys.argv[1]).resolve(), fixture, host)
        if run.returncode or not json.loads(run.stdout)["ok"]:
            raise RuntimeError((run.stdout + run.stderr)[:1500])
        return Image.open(path).convert("RGB")

    source = "Hello world 123"
    original = render("original", source, "none")
    for mode, text in [("uppercase", "HELLO WORLD 123"), ("lowercase", "hello world 123"),
                       ("capitalize", "Hello World 123")]:
        reference = render(mode + "-literal", text, "none")
        actual = render(mode, source, mode)
        assert ImageChops.difference(original, reference).getbbox(), mode
        assert ImageChops.difference(reference, actual).getbbox() is None, mode
        print(host, mode, "matches literal text")
