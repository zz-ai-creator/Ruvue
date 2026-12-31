"""Check resolution changes at constant logical size on Chrome and both native hosts."""
import argparse
import json
from pathlib import Path

from native_hosts import NativeHosts
from PIL import Image, ImageChops
from browser_case import chrome, page_for
from viewport_case import live, reject_zero_width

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


def prepare(browser, out, options):
    (out/"App.rv").write_text(
        f'<template><window width="320px" height="240px">{markup}</window></template>'
        '<script lang="rust">struct State {mounted:bool} fn init()->State {State{mounted:true}} impl State {}</script><style>'+css+'</style>',encoding="utf8")
    sizes = [(320, 240, s) for s in (1, 1.25, 1.5, 2, 1.25, 1)]
    return live(browser, out, "<!doctype html><style>" + css + "</style>" + markup, sizes)


if __name__ == "__main__":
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
    hosts = NativeHosts()
    with chrome(args.browser) as browser:
        steps, verify = prepare(browser, out, options)
    for mode in ("required", "off"):
        for path in out.glob("resize-*.png"):
            if path.stem.removeprefix("resize-").isdigit():
                path.unlink()
        (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
        hosts.run(args.cli.resolve(), out, mode, *options).check_returncode()
        verify(mode)
        reject_zero_width(args.cli.resolve(), out, mode, *options)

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
            '<script lang="rust">struct State {mounted:bool} fn init()->State {State{mounted:true}} impl State {}</script>'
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
