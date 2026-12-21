"""Verify the reset boundary between grid-template and grid implicit tracks."""
from paint_triplet import Triplet
from grid_keywords import markup

css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px;height:96px;background:white}
.slot,.inner {width:96px;height:96px}
.slot {display:grid;grid-auto-columns:24px;grid-auto-rows:32px}
.inner {display:grid;grid-auto-rows:inherit;grid-auto-columns:inherit}
.ink {background:blue}
.first .inner {grid-template:initial}
.second .inner {grid:unset}
.third .inner {grid-auto-columns:initial}
.stage:has(:checked) .slot {grid-auto-columns:40px;grid-auto-rows:48px}
"""

fixture = Triplet('target/css-grid-implicit', markup, css)

if __name__ == "__main__":
    fixture.run()
