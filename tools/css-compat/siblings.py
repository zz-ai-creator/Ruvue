"""Compare state-conditioned sibling paint in Chrome and both native paths."""
import argparse
import hashlib
import json
from pathlib import Path

from PIL import Image, ImageChops
from browser_case import chrome, page_for
from visual_policy import compare, regions

from native_hosts import NativeHosts

import sys
root = Path(__file__).resolve().parent


def prepare(browser, out, options):
    sheet = (root / "node_modules/daisyui/components/swap.css").read_bytes()
    assert hashlib.sha256(sheet).hexdigest() == (
        "7ad1b5f00731fc12a2f4300d776db1a966e7c1eaac47d7e1b5612ead5b2ba93d")
    (out / "library.css").write_bytes(sheet)
    # The frozen Windows fixture uses CRLF regardless of Git checkout settings.
    source = (root / "Siblings.rv").read_bytes().replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
    if ("--flex" in options):
        # Exercise inline-grid blockification separately from inline layout.
        source = source.replace(b"<style>", b"<style>body {display:flex;flex-direction:column;align-items:flex-start;}")
    (out / "App.rv").write_bytes(source)
    markup = source.decode().split("<template",1)[1].split(">",1)[1].split("</template>")[0]
    css = source.decode().split("<style>")[1].split("</style>")[0]
    frames = [
        ("initial", [], False),
        ("other", ["Tab", "Space"], False),
        ("selected", ["Tab", "Space"], True),
        ("reset", ["Space"], False),
    ]
    steps = []
    zones = {}
    with page_for(browser, 320, 200) as page:
        page.set_content("<!doctype html><style>" + sheet.decode() + css + "</style>" + markup)
        # The last two inputs share the native model.
        page.evaluate("""() => {
        const [, source, swap] = document.querySelectorAll("input");
        source.addEventListener("change", () => {swap.checked = source.checked});
    }""")
        for name, keys, selected in frames:
            for key in keys:
                page.keyboard.press(key)
                steps.append({"key": key})
            steps.extend([{"advanceMs": 1000}, {"screenshot": str(out / (name + ".png"))}])
            page.screenshot(path=out / ("chrome-" + name + ".png"), animations="disabled")
            zones[name] = regions(page)

    def verify(tag):
        for step in steps:
            if "screenshot" in step:
                path = Path(step["screenshot"])
                path.replace(out / (tag + "-" + path.name))
        assert (out / "library.css").read_bytes() == sheet
        report = {}
        for name, _, selected in frames:
            images = {}
            expected = [512 if selected else 0, 0 if selected else 512,
                        192 if selected else 0, 384 if selected else 128]
            for host in ("chrome", tag):
                image = Image.open(out / (host + "-" + name + ".png")).convert("RGB")
                images[host] = image
                colors = {rgb: n for n, rgb in image.getcolors(64000)}
                counts = [colors.get(rgb, 0) for rgb in [(190, 35, 83), (19, 140, 75),
                                                       (49, 74, 197), (174, 70, 208)]]
                print(host, name, counts)
                assert counts == expected, (host, name, counts, expected)
            if tag == "off":
                assert images[tag].tobytes() == Image.open(out / ("required-" + name + ".png")).convert("RGB").tobytes()
            delta = ImageChops.difference(images["chrome"], images[tag])
            pixels = sum(n for n, rgb in delta.getcolors(64000) if any(rgb))
            report[name] = dict(changed=pixels, bbox=delta.getbbox())
            print(name, report[name])
            if "--strict" in options:
                compare(images["chrome"], images[tag], zones[name])
        (out / "comparison.json").write_text(json.dumps(report, indent=2), encoding="utf8")

    return steps, verify


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path, required=True)
    parser.add_argument("--flex", action="store_true")
    parser.add_argument("--strict", action="store_true")
    args = parser.parse_args()
    out = root.parents[1] / ("target/css-siblings-flex" if args.flex else "target/css-siblings")
    out.mkdir(exist_ok=True, parents=True)
    with chrome(args.browser) as browser:
        steps, verify = prepare(browser, out, sys.argv[1:])
    (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required", "off"):
        for step in steps:
            if "screenshot" in step:
                Path(step["screenshot"]).unlink(missing_ok=True)
        run = hosts.run(args.cli.resolve(), out, mode)
        if run.returncode:
            raise RuntimeError((run.stdout + run.stderr)[:1800])
        verify(mode)
