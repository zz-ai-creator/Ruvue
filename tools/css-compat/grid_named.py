"""Compare inherited line names, named areas and a named span in both hosts."""
from paint_triplet import Triplet
from grid_keywords import markup

css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px;height:96px;background:white}
.slot,.inner {display:grid;width:96px;height:96px;grid-template-rows:96px}
.inner {grid-column:1 / 4;grid-template:inherit}
.ink {background:blue;height:32px}
.first {grid-template-columns:[slot] 16px [slot] 32px [last] 48px}
.first .ink {grid-column:slot 2 / last}
.second {grid-template-columns:24px 32px 40px;grid-template-areas:"a b b"}
.second .ink {grid-area:b}
.third {grid-template-columns:24px [end] 32px [end] 40px}
.third .ink {grid-column:1 / span 2 end}
.stage:has(:checked) .first {grid-template-columns:[slot] 32px [slot] 48px [last] 16px}
.stage:has(:checked) .second {grid-template-areas:"b b a"}
.stage:has(:checked) .third .ink {grid-column-end:span 1 end}
"""

fixture = Triplet('target/css-grid-named', markup, css)

if __name__ == "__main__":
    fixture.run()
