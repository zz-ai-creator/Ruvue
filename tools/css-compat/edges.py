"""Check physical and logical border cascade and reset against Chrome."""
from paint_triplet import Triplet

markup = """<div class="stage"><div class="row"><div class="physical"></div><div class="logical"></div><div class="block"><div class="child"></div></div></div><input type="checkbox" aria-label="Toggle"/></div>"""
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white;color:#0000ff}
.row {display:flex;gap:8px}
.physical,.logical,.block {box-sizing:border-box;width:96px;height:96px;background-color:white}
.physical {border-top:6px solid currentColor;border-bottom:solid red 4px}
.logical {direction:rtl;border-inline:5px solid red;border-inline-start:8px solid blue}
.block {border:0;border-block:solid green 4px;border-block-width:5px 8px}
.stage:has(:checked) .physical {border-top:none;border-bottom-color:blue}
.stage:has(:checked) .logical {direction:ltr}
.stage:has(:checked) .block {border-block:none}
"""

fixture = Triplet('target/css-edges', markup, css)

if __name__ == "__main__":
    fixture.run()
