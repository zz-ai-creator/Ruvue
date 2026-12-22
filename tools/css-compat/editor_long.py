"""Run identical multiline editing scenarios on development and static Rust."""
import json
import os
import sys
import tomllib
from pathlib import Path
from PIL import Image, ImageChops
from native_hosts import NativeHosts

APP = """<template><window width="400px" height="200px">
<textarea aria-label="Article" v-model="state"/>
</window></template>
<script lang="rust">type State=String;</script>
<style>textarea {width:360px;height:144px;font-size:16px;line-height:22px}</style>"""


def scenario(n):
    text = "\n".join(f"Line {i:05} 中文" for i in range(n))
    def value(s):
        return {"assertValue":{"label":"Article","value":s}}
    return [
        {"focus":"Article"}, {"type":text}, value(text), {"screenshot":"tail.png"},
        {"key":"Shift+ArrowUp"},
        {"assertSelection":{"label":"Article","text":"\n"+text.splitlines()[-1]}},
        {"key":"ArrowRight"}, {"ime":{"preedit":"ni"}},
        {"assertComposition":text+"ni"}, value(text),
        {"ime":{"cancel":True}}, {"assertComposition":None}, value(text),
        {"ime":{"preedit":"ni"}}, {"ime":{"commit":"你"}}, value(text+"你"),
        {"key":"Control+z"}, value(text), {"key":"Control+y"}, value(text+"你"),
        {"key":"Control+a"}, {"key":"ArrowLeft"}, {"screenshot":"head.png"},
        {"key":"Control+a"}, {"key":"ArrowRight"}, value(text+"你"),
        {"screenshot":"return.png"},
    ]


if __name__ == "__main__":
    cli, out = map(Path,sys.argv[1:3])
    if os.environ.get("EDITOR_WINDOW"):
        manifest = Path(os.environ["RUVIS_PATH"]) / "crates/ruvis/Cargo.toml"
        capabilities = tomllib.loads(manifest.read_text(encoding="utf8"))["package"]["metadata"]["ruvis"]["capabilities"]
        assert capabilities.get("editor-window") == 1
    out.mkdir(parents=True,exist_ok=True)
    (out/"App.rv").write_text(APP,encoding="utf8")
    for n in map(int,sys.argv[3:] or [1000,10000]):
        hosts = NativeHosts()
        actions = scenario(n)
        (out/"steps.json").write_text(json.dumps(actions,ensure_ascii=False),encoding="utf8")
        for mode in ("required","off"):
            samples=out/f"{n}-{mode}.txt"
            prior = samples.stat().st_size if samples.exists() else 0
            os.environ["EDITOR_STEP_LOG"]=str(samples.resolve())
            frames = ("tail", "head", "return")
            for key in frames:
                (out / f"{key}.png").unlink(missing_ok=True)
            result = hosts.run(cli.resolve(),out,mode)
            if result.returncode:
                raise RuntimeError((result.stdout+result.stderr)[:500])
            if os.environ.get("EDITOR_WINDOW"):
                exe = Path(json.loads(result.stdout)["executable"])
                assert "scene.set_editor_window(h,true)" in exe.with_name("main.rs").read_text(encoding="utf8")
            if os.environ.get("EDITOR_TIMED"):
                steps = samples.read_bytes()[prior:].decode().splitlines()
                assert [int(s.split()[0]) for s in steps] == list(range(len(actions)))
                print("us", [int(s.split()[1]) for s in steps])
            for key in frames:
                pic=Image.open(out/f"{key}.png").convert("RGB")
                assert pic.size == (400, 200), (mode, key, pic.size)
                pic.save(out/f"{n}-{mode}-{key}.png")
                if mode=="off":
                    assert ImageChops.difference(pic,Image.open(out/f"{n}-required-{key}.png")).getbbox() is None
            assert ImageChops.difference(pic,Image.open(out/"head.png").convert("RGB")).getbbox()
            print(n,mode,"passed")
