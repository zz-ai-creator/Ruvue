"""Compare subtree alpha, signed offsets, filter order, and reset."""
from paint_triplet import Triplet

markup = """<div class="stage"><div class="row">
<div class="first"><div class="child"></div></div>
<div class="second"><div class="child"></div></div>
<div class="third"><div class="child"></div></div>
</div><input type="checkbox" aria-label="Toggle"/></div>"""
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px}
.first,.second,.third {width:96px;height:96px;display:flex;align-items:center;justify-content:center}
.child {width:24px;height:24px;background:#204060}
.first {filter:drop-shadow(24px 16px);color:#306090}
.second {filter:drop-shadow(rgb(255 0 0) -28px 0) invert(1)}
.third {filter:drop-shadow(0 -26px 0 blue) drop-shadow(26px 0 green)}
.stage:has(:checked) .row > div {filter:none}
"""

fixture = Triplet('target/css-drop-shadow', markup, css)

if __name__ == "__main__":
    fixture.run()
