"""Check atomic line sizing against true flex items sharing the same CSS."""
from paint_triplet import Triplet

markup = '<div class="stage"><div class="row">' + ''.join(
    f'<div class="slot {name}"><div class="a"></div><div class="b"></div></div>'
    for name in ("first", "second", "third")
) + '</div><input type="checkbox" aria-label="Toggle"/></div>'
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px}
.slot {width:96px;height:96px;overflow:hidden;background:#ddd}
.a {display:inline-block;width:32px;height:32px;background:red}
.b {display:inline-flex;width:32px;height:32px;background:blue}
.first .a,.third .a {flex:1 1 8px;align-self:flex-end}
.first .b {margin-left:auto}
.second {white-space:nowrap}
.second .a {width:72px}
.second .b {width:64px}
.third {display:flex}
.stage:has(:checked) .a {width:48px}
.stage:has(:checked) .b {width:40px}
"""

fixture = Triplet('target/css-atomic-sizing', markup, css)

if __name__ == "__main__":
    fixture.run()
