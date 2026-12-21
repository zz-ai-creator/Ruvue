"""Compare moving grid starts against fixed ends, spans and inherited tracks."""
from paint_triplet import Triplet

markup = '<div class="stage"><div class="row">' + ''.join(
    f'<div class="slot {name}"><div class="inner"><div class="ink"></div></div></div>'
    for name in ("first", "second", "third")
) + '</div><input type="checkbox" aria-label="Toggle"/></div>'
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px;height:96px;background:white}
.slot,.inner {width:96px;height:96px;display:grid;grid-template-columns:24px 24px 24px 24px;grid-template-rows:96px}
.inner {grid-column:1 / 5}
.ink {background:blue;height:32px}
.first .ink {grid-column:1 / 4}
.second .ink {grid-column:1 / span 3}
.third {grid-template-columns:20px 76px}
.third .inner {grid-column:1 / 3;grid-template:inherit}
.third .ink {grid-column:2 / 3}
.stage:has(:checked) .first .ink,.stage:has(:checked) .second .ink {grid-column-start:2}
.stage:has(:checked) .third {grid-template-columns:48px 48px}
"""

fixture = Triplet('target/css-grid-keywords', markup, css)

if __name__ == "__main__":
    fixture.run()
