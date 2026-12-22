"""Measure the blur kernel separately from the solid foreground."""
from paint_triplet import Triplet
from drop_shadow import css, markup


def check_shadow(state, image):
    # Guard against empty references or a hard edge.
    strip = [image.getpixel((x, 48))[0] for x in (72, 80, 84, 88)]
    if state == "changed":
        assert strip == [255]*4, strip
    else:
        assert strip[0] < strip[1] < strip[2] < strip[3], strip

fixture = Triplet('target/css-drop-shadow-blur', markup, css.replace('drop-shadow(24px 16px)', 'drop-shadow(24px 0 4px black)'), reference=check_shadow, soft_shadow=True)

if __name__ == "__main__":
    fixture.run()
