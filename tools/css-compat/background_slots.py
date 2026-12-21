"""Check empty image slots, final colors and double-position stops."""
from paint_triplet import Triplet
from background_stack import markup

css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px}
.first,.second,.third {width:96px;height:96px;overflow:hidden;background-color:blue}
.first {background-image:none,linear-gradient(#ff000080 0% 25%,#ff000080 75% 100%),none}
.second {background:radial-gradient(transparent,transparent),none lime}
.third {background:#ff00ff linear-gradient(transparent,transparent)}
.stage:has(:checked) .first {background-image:none,none}
.stage:has(:checked) .second {background:none,linear-gradient(#ff000080,#ff000080) blue}
.stage:has(:checked) .third {background:none,none}
"""

fixture = Triplet('target/css-background-slots', markup, css)

if __name__ == "__main__":
    fixture.run()
