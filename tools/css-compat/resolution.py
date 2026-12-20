"""Check resolution changes at constant logical size on Chrome and both native hosts."""
import argparse
import json
from pathlib import Path

from native_hosts import NativeHosts
from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument("--browser", type=Path, required=True)
parser.add_argument("--ruvis-path", type=Path)
args = parser.parse_args()
options = ["--ruvis-path",str(args.ruvis_path.resolve())] if args.ruvis_path else []
out = Path(__file__).resolve().parents[2] / "target/css-resolution"
if args.ruvis_path:
    out=out.with_name(out.name+"-candidate")
out.mkdir(exist_ok=True, parents=True)
css = """
body {margin:0;background:white}
.panel {width:128px;height:96px;background:black}
.child {width:32px;height:32px;background:blue}
@media (min-resolution:120dpi) {.panel {background:red}}
@media (resolution:1.25dppx) {.child {width:64px}}
@media (1.25x < resolution < 2dppx) {.panel {background:green}}
@media (resolution >= 70dpcm) {.child {width:96px}}
@media (min-resolution:2x) and (width:320px) {.panel {background:purple}}
@media (max-resolution:96dpi) {.child {height:64px}}
"""
markup = '<div class="panel"><div class="child"></div></div>'
hosts = NativeHosts()
(out/"App.rv").write_text(
    f'<template><window width="320px" height="240px">{markup}</window></template>'
    '<script setup lang="ts">const mounted=ref(true)</script><style>'+css+'</style>',encoding="utf8")
with sync_playwright() as pw:
    browser=pw.chromium.launch(executable_path=args.browser)
    frames=[]
    for index,scale in enumerate([1,1.25,1.5,2,1.25,1]):
        w,h=320,240
        ref=browser.new_page(viewport={"width":w,"height":h},device_scale_factor=scale)
        ref.set_content("<!doctype html><style>"+css+"</style>"+markup)
        ref.screenshot(path=out/f"resize-chrome-{index}.png")
        ref.close()
        frames.append(dict(width=w,height=h,scale=scale))
    browser.close()
for mode in ("required","off"):
    steps=[]
    for i,viewport in enumerate(frames):
        path=out/f"resize-{mode}-{i}.png"
        path.unlink(missing_ok=True)
        steps.extend([{"setViewport":viewport},{"screenshot":str(path)}])
    (out/"steps.json").write_text(json.dumps(steps),encoding="utf8")
    result=hosts.run(args.cli.resolve(),out,mode,*options)
    if result.returncode:
        raise RuntimeError((result.stdout+result.stderr)[:1600])
    for i,viewport in enumerate(frames):
        actual=Image.open(out/f"resize-{mode}-{i}.png").convert("RGB")
        expected=Image.open(out/f"resize-chrome-{i}.png").convert("RGB")
        assert actual.size==expected.size,(mode,viewport,actual.size)
        delta=ImageChops.difference(actual,expected).getbbox()
        assert delta is None,(mode,viewport,delta)
    print(mode,"six live resize frames RGB identical")

    invalid={"setViewport":{"width":0,"height":240,"scale":1}}
    (out/"steps.json").write_text(json.dumps([invalid]),encoding="utf8")
    rejected=hosts.run(args.cli.resolve(),out,mode,*options)
    assert rejected.returncode, "A zero-sized viewport must be rejected"
    diagnostic=json.loads(rejected.stdout)["diagnostics"][0]
    assert diagnostic["action"]=="setViewport" and "Invalid viewport width" in diagnostic["message"], diagnostic

if args.ruvis_path:
    # Adjacent f32 scales produce the same physical AND logical dimensions.
    # No browser comparison here: assert directly against the supplied scale.
    import struct
    def f32(value):
        return struct.unpack("f", struct.pack("f", value))[0]
    a, b = 1.886436104774475, 1.8864362239837646
    assert round(240*a) == round(240*b) == 453
    assert f32(453/a) == f32(453/b)
    (out/"App.rv").write_text(
        '<template><window width="240px" height="240px"><div class="probe"></div></window></template>'
        '<script setup lang="ts">const mounted=ref(true)</script>'
        '<style>.probe{width:100px;height:100px;background:red}'
        f'@media (min-resolution:{b}dppx){{.probe{{background:blue}}}}</style>',encoding="utf8")
    for mode in ("required","off"):
        steps=[]
        paths=[]
        for index,scale in enumerate([a,b,a]):
            path=out/f"adjacent-{mode}-{index}.png"
            path.unlink(missing_ok=True)
            paths.append(path)
            steps.extend([{"setViewport":dict(width=240,height=240,scale=scale)},{"screenshot":str(path)}])
        (out/"steps.json").write_text(json.dumps(steps),encoding="utf8")
        result=hosts.run(args.cli.resolve(),out,mode,*options)
        if result.returncode:
            raise RuntimeError((result.stdout+result.stderr)[:1600])
        for path,color in zip(paths,[(255,0,0),(0,0,255),(255,0,0)]):
            with Image.open(path) as image:
                assert image.size==(453,453), image.size
                assert image.convert("RGB").getpixel((80,80))==color, path
        print(mode,"adjacent f32 resolution boundaries passed")
