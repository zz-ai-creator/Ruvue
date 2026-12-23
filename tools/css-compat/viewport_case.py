"""Common CSS viewport screenshots and the separate CLI error contract."""
import json
from visual_policy import reference_rgb
from PIL import Image, ImageChops
from native_hosts import NativeHosts


def live(browser, folder, html, sizes):
    steps = []
    for i, (w, h, scale) in enumerate(sizes):
        viewport = dict(width=w, height=h)
        page = browser.new_page(viewport=viewport, device_scale_factor=scale)
        try:
            page.set_content(html)
            page.screenshot(path=folder / f"chrome-{i}.png")
        finally:
            page.close()
        steps.extend([{"setViewport": dict(viewport, scale=scale)},
                      {"screenshot": str(folder / f"resize-{i}.png")}])

    def verify(mode):
        for i, viewport in enumerate(sizes):
            actual = Image.open(folder / f"resize-{i}.png").convert("RGB")
            expected = reference_rgb(folder / f"chrome-{i}.png")
            assert actual.size == expected.size, (mode, viewport, actual.size)
            delta = ImageChops.difference(actual, expected).getbbox()
            assert delta is None, (mode, viewport, delta)
    return steps, verify


def reject_zero_width(cli, fixture, mode, *options):
    invalid = {"setViewport": {"width": 0, "height": 240, "scale": 1}}
    (fixture / "steps.json").write_text(json.dumps([invalid]), encoding="utf8")
    rejected = NativeHosts().run(cli, fixture, mode, *options)
    assert rejected.returncode, "A zero-sized viewport must be rejected"
    diagnostic = json.loads(rejected.stdout)["diagnostics"][0]
    assert diagnostic["action"] == "setViewport" and "Invalid viewport width" in diagnostic["message"], diagnostic
    return dict(action=diagnostic["action"], message=diagnostic["message"], code=rejected.returncode)
