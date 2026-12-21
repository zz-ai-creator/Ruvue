"""Compare axis-aligned subtree alpha masks before and after reset."""
from paint_triplet import Triplet
from linear_fields import markup

css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px;height:96px;background:white}
.first,.second,.third {width:96px;height:64px;overflow:hidden;background-color:black}
.first {mask-image:linear-gradient(to right, black, transparent)}
.second {mask-image:linear-gradient(-90deg, black, transparent)}
.third {mask:linear-gradient(0, black, transparent)}
.stage:has(:checked) .row > div {mask-image:none}
"""

fixture = Triplet('target/css-linear-masks', markup, css)

if __name__ == "__main__":
    fixture.run()
