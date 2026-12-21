"""Strict comparison of linear background and mask directions on rectangles."""
from paint_triplet import Triplet

markup = """<div class="stage"><div class="row"><div class="first"></div><div class="second"></div><div class="third"></div></div><input type="checkbox" aria-label="Toggle"/></div>"""
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px;height:96px;background:white}
.first,.second,.third {width:96px;height:64px;overflow:hidden;background-color:black}
.first {mask-image:linear-gradient(to right, black, transparent)}
.second {mask-image:linear-gradient(to top left, black, transparent)}
.third {background-image:linear-gradient(to left top, black, white)}
.stage:has(:checked) .row > div {mask-image:none;background-image:none}
"""
if __name__ == "__main__":
    Triplet("target/css-linear-fields",markup,css).run()
