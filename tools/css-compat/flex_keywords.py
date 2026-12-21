"""Compare inherited flow, flex sizing and content-box reset across a toggle."""
from paint_triplet import Triplet

markup = '<div class="stage"><div class="row">' + ''.join(
    f'<div class="slot {name}"><div class="inner"><div class="ink"></div></div></div>'
    for name in ("first", "second", "third")
) + '</div><input type="checkbox" aria-label="Toggle"/></div>'
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px;height:96px;background:white}
.slot {display:flex;width:96px;height:96px}
.inner {display:flex;width:96px;height:96px}
.ink {background:blue;width:24px;height:32px}
.first {flex-flow:row-reverse nowrap}
.first .inner {flex-flow:inherit}
.second .inner {flex:0 0 64px}
.second .ink {flex:inherit}
.third .ink {box-sizing:border-box;padding:8px;box-sizing:unset}
.stage:has(:checked) .first {flex-flow:column-reverse nowrap}
.stage:has(:checked) .second .ink {flex:initial}
.stage:has(:checked) .third .ink {box-sizing:border-box}
"""

fixture = Triplet('target/css-flex-keywords', markup, css)

if __name__ == "__main__":
    fixture.run()
