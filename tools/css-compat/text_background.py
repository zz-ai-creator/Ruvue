"""Check solid text box backgrounds and state rollback independently of font rasterization."""
import sys
from paint_triplet import Triplet

markup = """<div class="stage"><div class="row"><text class="a">A</text><text class="b">B</text><text class="c">C</text></div><input type="checkbox" aria-label="Toggle"/></div>"""
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px;background:#0000ff}
text {width:96px;height:96px;color:transparent}
.a {background-color:red}
.b {background:#ff000080}
.c {background-color:transparent}
.stage:has(:checked) .a {background:none}
.stage:has(:checked) .b {background-color:initial}
.stage:has(:checked) .c {background:green}
"""
unclipped = Triplet("target/css-text-background", markup, css)
fixture = Triplet("target/css-text-background-clipped", markup, css+"text {overflow:clip}")

if __name__ == "__main__":
    if "--clipped" in sys.argv:
        sys.argv.remove("--clipped")
        fixture.run()
    else:
        unclipped.run()
