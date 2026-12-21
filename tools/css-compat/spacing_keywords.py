"""Compare inherited spacing and logical overrides across dynamic parent styles."""
from paint_triplet import Triplet

markup = '<div class="stage"><div class="row">' + ''.join(
    f'<div class="slot {name}"><div class="inner"><div class="ink"></div><div class="ink"></div></div></div>'
    for name in ("first", "second", "third")
) + '</div><input type="checkbox" aria-label="Toggle"/></div>'
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px;height:96px;background:white}
.slot {display:flex;align-items:flex-start;width:96px;height:96px;box-sizing:border-box;font-size:16px}
.inner {display:flex;font-size:8px}
.ink {background:blue;width:12px;height:24px}
.first {padding:4px 0 0 1em}
.first .inner {padding-left:20vw;padding:inherit}
.second {gap:4px 12px}
.second .inner {gap:inherit}
.third .inner {margin:calc(4px + 2px) 0 0 8px}
.third .ink {margin-inline-start:inherit}
.stage:has(:checked) .first {padding-inline-start:8px}
.stage:has(:checked) .second {column-gap:4px}
.stage:has(:checked) .third .inner {margin-left:12px}
"""

fixture = Triplet('target/css-spacing-keywords', markup, css)

if __name__ == "__main__":
    fixture.run()
