"""Check reversed and coincident lines as well as placement reset."""
from paint_triplet import Triplet
from grid_keywords import markup

css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px;height:96px;background:white}
.slot,.inner {width:96px;height:96px}
.inner {display:grid;grid-template-columns:repeat(4, 24px);grid-template-rows:96px}
.ink {height:32px;background:blue}
.first .ink {grid-column:4 / 2}
.second .ink {grid-column:3 / 3}
.third .ink {grid-area:1 / 2 / 2 / 5}
.stage:has(:checked) .ink {grid-area:unset}
"""

fixture = Triplet('target/css-grid-lines', markup, css)

if __name__ == "__main__":
    fixture.run()
