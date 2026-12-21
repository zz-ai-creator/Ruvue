"""Exercise opposing layer orders, base color, and background resets."""
from paint_triplet import Triplet

markup = """<div class="stage"><div class="row"><div class="first"></div><div class="second"></div><div class="third"></div></div><input type="checkbox" aria-label="Toggle"/></div>"""
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px}
.first,.second,.third {width:96px;height:96px;overflow:hidden;background-color:blue}
.first {background-image:linear-gradient(to right, #ff000080, #ff000080),radial-gradient(lime, lime)}
.second {background-image:radial-gradient(lime, lime),linear-gradient(to right, #ff000080, #ff000080)}
.third {background-image:conic-gradient(transparent, transparent),linear-gradient(rgb(255 0 0 / 50%),rgb(255 0 0 / 50%))}
.stage:has(:checked) .row > div {background-image:none}
.stage:has(:checked) .second {background:yellow}
"""
if __name__ == "__main__":
    Triplet("target/css-background-stack",markup,css).run()
