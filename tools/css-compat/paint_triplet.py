"""Compare three 96px regions before, during and after a checkbox toggle."""
import argparse
import json
from pathlib import Path

from native_hosts import NativeHosts
from visual_policy import reference_rgb
from PIL import Image, ImageChops
from dataclasses import dataclass
from typing import Callable
from browser_case import chrome, page_for
from visual_policy import compare

def native_source(markup, css, scripted=False, external=False):
    script = '<script lang="rust">type State=bool;</script>'
    if scripted:
        script = '<script lang="rust">struct State {state:bool} fn init()->State {State{state:false}} impl State {}</script>'
    style = '<style src="style.css"></style>' if external else '<style>' + css + '</style>'
    return (
        '<template><window width="320px" height="140px">' +
        markup.replace('<input ', '<input v-model="state" ') +
        '</window></template>' + script + style)


def browser_source(markup, css):
    return "<!doctype html><style>" + css + "</style>" + markup


FRAMES = {"base": (), "changed": ("Tab", "Space"), "reset": ("Space",)}


@dataclass(frozen=True)
class Triplet:
    folder: str
    markup: str
    css: str
    blur: bool = False
    check_layout: Callable | None = None
    external: bool = False
    reference: Callable | None = None
    soft_shadow: bool = False

    def prepare(self, browser, out, scripted, references=None):
        if self.external:
            (out / "style.css").write_text(self.css, encoding="utf8")
        source = native_source(self.markup, self.css, scripted, self.external)
        (out / "App.rv").write_text(source, encoding="utf8")
        # Inputs and keyboard sequence are identical for a Rust/TS pair.
        # Only share in-memory Chrome frames within this browser invocation.
        html = browser_source(self.markup, self.css)
        if references is None:
            references = {}
        if html not in references:
            with page_for(browser, 320, 140) as page:
                page.set_content(html)
                frames = []
                for keys in FRAMES.values():
                    for key in keys:
                        page.keyboard.press(key)
                    frames.append(page.screenshot())
                references[html] = frames
        steps = []
        for name, pixels in zip(FRAMES, references[html], strict=True):
            steps.extend({"key": key} for key in FRAMES[name])
            screenshot = out / ("chrome-" + name + ".png")
            screenshot.write_bytes(pixels)
            if self.reference:
                with Image.open(screenshot) as image:
                    self.reference(name, image)
            steps.append({"screenshot": str(out / (name + ".png"))})
        return steps

    def verify(self, out, mode):
        mismatches = []
        for name in FRAMES:
            image = Image.open(out / f"{name}.png").convert("RGB")
            if mode in ("required", "off"):
                image.save(out / f"{mode}-{name}.png")
            if mode == "off":
                other = Image.open(out / f"required-{name}.png").convert("RGB")
                assert ImageChops.difference(image, other).getbbox() is None
            expected = reference_rgb(out / f"chrome-{name}.png")
            assert image.size == expected.size == (320, 140)
            if self.check_layout:
                self.check_layout(name, expected)
                self.check_layout(name, image)
                print(mode, name, "wrap and logical clipping passed")
                continue
            for index in range(3):
                x = index * 104
                delta = ImageChops.difference(image, expected).crop((x, 0, x+96, 96))
                counts = delta.getcolors(96 * 96)
                changed = sum(n for n, color in counts if any(color))
                mae = sum(n * sum(color) for n, color in counts) / (96 * 96 * 3)
                if changed or mode in ("required", "off"):
                    print(mode, name, index, changed, round(mae, 4), delta.getbbox())
                if self.blur and name != "changed" and index < 2:
                    # Compare behavior at the discontinuity. Record every pixel deviation.
                    for frame in (image, expected):
                        left, right = (frame.getpixel((x+p, 48))[0] for p in (47, 48))
                        assert 0 < left < right < 255, (mode, name, index, left, right)
                elif self.soft_shadow and name != "changed" and index == 0:
                    self.reference(name, image)
                    compare(expected, image, [("blur", x, 0, x+96, 96, 0)], (x, 0, x+96, 96))
                elif changed:
                    mismatches.append((mode, name, index, changed, mae))
        assert not mismatches, mismatches

    def run(self):
        parser = argparse.ArgumentParser()
        parser.add_argument("cli", type=Path)
        parser.add_argument("--browser", type=Path, required=True)
        parser.add_argument("--script", action="store_true")
        args = parser.parse_args()
        out = Path(__file__).resolve().parents[2] / (self.folder + ("-script" if args.script else ""))
        out.mkdir(exist_ok=True, parents=True)
        with chrome(args.browser) as browser:
            steps = self.prepare(browser, out, args.script)
        (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
        hosts = NativeHosts()
        for mode in ("required", "off"):
            for name in FRAMES:
                (out / (name + ".png")).unlink(missing_ok=True)
            result = hosts.run(args.cli.resolve(), out, mode)
            if result.returncode:
                raise RuntimeError((result.stdout + result.stderr)[:1800])
            self.verify(out, mode)
