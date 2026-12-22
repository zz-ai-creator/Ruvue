"""Three homogeneous atomic lines. Strict initial, changed and restored RGB."""
import sys
from paint_triplet import Triplet

modes = ("isolate", "bidi-override", "isolate-override")
rows = "".join(
    f'<div class="line {mode}"><div class="a"></div><div class="b"></div><div class="c"></div></div>'
    for mode in modes
)
markup = ('<div class="stage"><div class="bands">' + rows +
          '</div><input type="checkbox" aria-label="Toggle"/></div>')
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;background:white}
.bands {display:flex;gap:8px}
.line {display:block;width:96px;height:96px;background:#eee;direction:ltr}
.line>div {display:inline-block;height:24px}
.a {width:24px;background:red}
.b {width:32px;background:blue;direction:rtl}
.c {width:40px;background:green}
.stage:has(:checked) .line {direction:rtl}
.stage:has(:checked) .line>.b {unicode-bidi:normal;direction:ltr}
"""
css += "".join(f".{mode}>.b {{unicode-bidi:{mode}}}" for mode in modes)
# Keep the adjacent focus-ring probe reproducible without changing its crop.
adjacent = "--adjacent" in sys.argv
if adjacent:
    sys.argv.remove("--adjacent")
else:
    css += ".stage {gap:12px}"
folder = "target/css-inline-bidi" + ("" if adjacent else "-separated")
Triplet(folder, markup, css).run()
