"""Check software compositing and reset against Chrome."""
from paint_triplet import Triplet

markup = """<div class="stage"><div class="row"><div class="inverse"></div><div class="blend"></div><div class="brightness"><div class="child"></div></div></div><input type="checkbox" aria-label="Toggle"/></div>"""
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white;color:#0000ff}
.row {display:flex;gap:8px}
.inverse,.blend,.brightness {width:96px;height:96px;background:#204060}
.row {background:#ff00ff}
.inverse {filter:invert(100%)}
.blend {mix-blend-mode:multiply}
.child {width:64px;height:64px;background:#80a040}
.brightness {filter:brightness(50%)}
.stage:has(:checked) .row div {filter:none;mix-blend-mode:normal}
"""

fixture = Triplet('target/css-composite', markup, css)

if __name__ == "__main__":
    fixture.run()
