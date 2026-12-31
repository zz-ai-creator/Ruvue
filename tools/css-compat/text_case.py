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
<script lang="rust">type State=bool;</script>
<style>
.box {display:flex;width:320px;height:160px;background-color:white;text-transform:CASE}
.sample {font-family:Arial;font-size:22px;color:black;font-kerning:none;
         font-variant-numeric:tabular-nums;font-variant-ligatures:no-common-ligatures;}
</style>"""

MODES = [("uppercase", "HELLO WORLD 123"), ("lowercase", "hello world 123"),
         ("capitalize", "Hello World 123")]


def fixtures():
    source = "Hello world 123"
    def render(content, case):
        return template.replace("CONTENT", content).replace("CASE", case)
    yield "original", render(source, "none")
    for mode, text in MODES:
        yield mode + "-literal", render(text, "none")
        yield mode, render(source, mode)


def compare(images):
    for mode, _ in MODES:
        reference = images[mode + "-literal"]
        assert ImageChops.difference(images["original"], reference).getbbox(), mode
        assert ImageChops.difference(reference, images[mode]).getbbox() is None, mode


if __name__ == "__main__":
    hosts = NativeHosts()
    for host in ("required", "off"):
        images = {}
        for slot, source in fixtures():
            fixture = rust_fixture(out, host, slot)
            (fixture / "steps.json").write_text('[{"screenshot":"actual.png"}]', encoding="utf8")
            (fixture / "App.rv").write_text(source, encoding="utf8")
            path = fixture / "actual.png"
            path.unlink(missing_ok=True)
            run = hosts.run(Path(sys.argv[1]).resolve(), fixture, host)
            if run.returncode or not json.loads(run.stdout)["ok"]:
                raise RuntimeError((run.stdout + run.stderr)[:1500])
            images[slot] = Image.open(path).convert("RGB")
        compare(images)
