"""Compare inherited grid alignment, flex resets and safe overflow positioning."""
from paint_triplet import Triplet

markup = '<div class="stage"><div class="row">' + ''.join(
    f'<div class="slot {name}"><div class="inner"><div class="ink"></div></div></div>'
    for name in ("first", "second", "third")
) + '</div><input type="checkbox" aria-label="Toggle"/></div>'
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px;height:96px;background:white}
.slot,.inner {width:96px;height:96px}
.ink {background:blue;width:24px;height:32px}
.first,.first .inner {display:grid;grid-template-columns:96px;grid-template-rows:96px}
.first {place-items:safe center unsafe end}
.first .inner {place-items:inherit}
.second .inner {display:flex;align-items:end;justify-content:center}
.second .ink {align-self:start;align-self:unset}
.third .inner {display:flex;overflow:hidden;justify-content:safe center}
.third .ink {flex:none;width:120px;box-sizing:border-box;border-left:8px solid red}
.stage:has(:checked) .first {place-items:end safe center}
.stage:has(:checked) .second .inner {align-items:initial;justify-content:unset}
.stage:has(:checked) .third .inner {justify-content:unsafe center}
"""

fixture = Triplet('target/css-alignment', markup, css)

if __name__ == "__main__":
    fixture.run()
