"""Check conditional layout against Chrome, including negated invalid spacing."""
from paint_triplet import Triplet

markup = '<div class="stage"><div class="row">' + ''.join(
    f'<div class="slot {name}"><div class="ink"></div><div class="ink"></div></div>'
    for name in ("first", "second", "third")
) + '</div><input type="checkbox" aria-label="Toggle"/></div>'
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px;height:96px}
.slot {display:flex;width:96px;height:96px;box-sizing:border-box;font-size:16px}
.ink {background:blue;width:12px;height:24px}
@supports (gap:normal 1em) and (grid-column-gap:5%) {
  .first {gap:normal 1em}
  .stage:has(:checked) .first {column-gap:4px}
}
@supports (padding-inline:1em 4pt) and (margin: auto -2px 0 3%) {
  .second {padding-inline:1em 4pt}
  .stage:has(:checked) .second {margin-top:8px}
}
@supports not ((gap:-1px) or (padding:1px -2%) or (margin-block:0 0 0)) {
  .third {padding:8px}
  @supports (inset:auto -10vh) and (left:inherit) {
    .stage:has(:checked) .third {padding-left:24px}
  }
}
@supports (column-gap:2px 3px) or (padding-top:auto) {
  .ink {background:red}
}
"""

fixture = Triplet('target/css-spacing-queries', markup, css)

if __name__ == "__main__":
    fixture.run()
