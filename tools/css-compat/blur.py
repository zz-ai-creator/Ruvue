"""Measure the software blur kernel against Chrome and assert removal and rollback."""
from paint_triplet import Triplet

box = '<div class="box"><div class="half"></div><div class="glass"></div></div>'
markup = ('<div class="stage"><div class="row">' + box * 3 +
          '</div><input type="checkbox" aria-label="Toggle"/></div>')
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px}
.box {position:relative;width:96px;height:96px;background:white}
.half {width:48px;height:96px;background:black}
.glass {position:absolute;inset:0}
.box:first-child {filter:blur(4px)}
.box:nth-child(2) .glass {backdrop-filter:blur(4px)}
.stage:has(:checked) .row div {filter:none;backdrop-filter:none}
"""

fixture = Triplet('target/css-blur', markup, css, blur=True)

if __name__ == "__main__":
    fixture.run()
