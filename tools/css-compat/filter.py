"""Compare daisyUI's original filter and drawer states in Chrome and both Ruvis hosts."""
import argparse
import hashlib
import json
from pathlib import Path
from native_hosts import NativeHosts

from PIL import Image, ImageChops
from browser_case import chrome, page_for

root = Path(__file__).resolve().parent


def prepare(browser, out, drawer):
    component = "drawer" if drawer else "filter"
    sheet = (root / "node_modules/daisyui/components" / (component + ".css")).read_bytes()
    expected = {
        "filter": "81920e5e761123f9acb0d986333a264d5e1784ab9926102d412865a3f9183e93",
        "drawer": "b9d12bae7fbfb2624158d75bfce6c23a0f3b987562c643f8b9e5576774fe24b0",
    }
    assert hashlib.sha256(sheet).hexdigest() == expected[component]
    (out / "library.css").write_bytes(sheet)
    app = (root / ("DrawerSide.rv" if drawer else "Filter.rv")).read_bytes()
    (out / "App.rv").write_bytes(app)
    markup = app.decode().split("<template",1)[1].split(">",1)[1].split("</template>")[0]
    frames = ["empty", "selected", "cleared"]
    steps = []
    with page_for(browser, 400, 200) as page:
        page.set_content('<!doctype html><style>' + sheet.decode() + '</style><body style="margin:0">' + markup)
        if drawer:
            # Mirror the shared boolean model in the native template.
            page.evaluate("""() => {
            const [source, toggle] = document.querySelectorAll("input");
            source.addEventListener("change", () => {toggle.checked = source.checked});
        }""")
        target = page.locator(".drawer-side" if drawer else "button")
        for name in frames:
            if name != "empty":
                if name == "selected":
                    page.keyboard.press("Tab")
                    steps.append({"key": "Tab"})
                page.keyboard.press("Space")
                steps.append({"key": "Space"})
            steps.extend([{"advanceMs": 1000}, {"screenshot": str(out / (name + ".png"))}])
            page.screenshot(path=out / ("chrome-" + name + ".png"), animations="disabled")
            assert target.is_visible() == (name == "selected")

    def verify(tag):
        for name in frames:
            (out / (name + ".png")).replace(out / (tag + "-" + name + ".png"))
        assert (out / "library.css").read_bytes() == sheet
        # A fixed author paint identifies the target without overriding its
        # visibility, scale, width, positioning or opacity from the imported sheet.
        report = {}
        for name in frames:
            images = {}
            boxes = {}
            for host in ("chrome", tag):
                image = Image.open(out / (host + "-" + name + ".png")).convert("RGB")
                assert image.size == (400, 200)
                images[host] = image
                pixels = sum(n for n, rgb in image.getcolors(80000) if rgb == (181, 23, 129))
                if drawer:
                    marker = ImageChops.difference(image, Image.new("RGB", image.size, (181, 23, 129)))
                    red, green, blue = marker.split()
                    marker = ImageChops.lighter(red, ImageChops.lighter(green, blue)).point(
                        lambda value: 255 if value == 0 else 0)
                    boxes[host] = marker.getbbox()
                    if name == "selected":
                        left, top, right, bottom = boxes[host]
                        assert (right - left, bottom - top, pixels) == (96, 64, 96 * 64), (host, boxes, pixels)
                print(host, name, pixels)
                assert (pixels > 0) == (name == "selected"), (host, name, pixels)
            if tag == "off":
                assert images[tag].tobytes() == Image.open(out / ("required-" + name + ".png")).convert("RGB").tobytes(), name
            delta = ImageChops.difference(images["chrome"], images[tag])
            changed = sum(n for n, rgb in delta.getcolors(80000) if any(rgb))
            report[name] = dict(changed=changed, peak=max(hi for _, hi in delta.getextrema()),
                                bbox=delta.getbbox())
            if boxes:
                report[name]["marker"] = boxes
            print(name, report[name])
        (out / "comparison.json").write_text(json.dumps(report, indent=2), encoding="utf8")

    return steps, verify


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--drawer", action="store_true")
    args = parser.parse_args()
    component = "drawer" if args.drawer else "filter"
    out = args.out.resolve() if args.out else root.parents[1] / ("target/css-" + component)
    out.mkdir(parents=True, exist_ok=True)
    with chrome(args.browser) as browser:
        steps, verify = prepare(browser, out, args.drawer)
    (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required", "off"):
        run = hosts.run(args.cli.resolve(), out, mode)
        (out / (mode + ".log")).write_bytes(run.stdout + run.stderr)
        run.check_returncode()
        verify(mode)
