"""Check actual line count and logical-axis clipping independently of glyph rasterization."""
from paint_triplet import Triplet

markup = """<div class="stage"><div class="row"><p>Test Test</p><div class="clip"><div class="ink"></div></div></div><input type="checkbox" aria-label="Toggle"/></div>"""
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;align-items:flex-start;gap:32px;height:96px}
p {margin:0;width:48px;font-family:Arial;font-size:16px;line-height:20px;background:red;text-wrap:wrap}
.clip {width:48px;height:48px;overflow-inline:hidden;overflow-block:hidden}
.ink {width:80px;height:80px;flex-shrink:0;background:blue}
.stage:has(:checked) p {text-wrap-mode:nowrap}
.stage:has(:checked) .clip {overflow-inline:visible;overflow-block:visible}
"""


def check(name, image):
    height = 20 if name == "changed" else 40
    size = 80 if name == "changed" else 48
    # Ink can obscure individual background pixels. Measure the painted box.
    red = [(x, y) for y in range(96) for x in range(72)
           if image.getpixel((x, y)) == (255, 0, 0)]
    blue = [(x, y) for y in range(96) for x in range(72, 168)
            if image.getpixel((x, y)) == (0, 0, 255)]
    xs, ys = zip(*red)
    assert (min(xs), max(xs), min(ys), max(ys)) == (0, 47, 0, height - 1), name
    assert blue == [(x, y) for y in range(size) for x in range(80, 80 + size)], (name, len(blue))

fixture = Triplet('target/css-wrapping', markup, css, check_layout=check)

if __name__ == "__main__":
    fixture.run()
