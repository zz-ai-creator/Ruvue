"""Require the same strict RGB comparison for a nonzero shadow sigma."""
from pathlib import Path
from PIL import Image
from drop_shadow import compare, css, markup

compare("target/css-drop-shadow-blur", markup,
        css.replace("drop-shadow(24px 16px)", "drop-shadow(24px 0 4px black)"))

# Guard against an empty oracle or a hard edge passing the image comparison.
out = Path(__file__).resolve().parents[2] / "target/css-drop-shadow-blur"
for state in ("base", "changed", "reset"):
    with Image.open(out / f"chrome-{state}.png") as image:
        strip = [image.getpixel((x,48))[0] for x in (72,80,84,88)]
        if state == "changed":
            assert strip == [255]*4, strip
        else:
            assert strip[0] < strip[1] < strip[2] < strip[3], strip
