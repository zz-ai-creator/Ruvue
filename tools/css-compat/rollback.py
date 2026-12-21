"""Compare partial shorthand rollback and computed invalidation with Chrome."""
from paint_triplet import Triplet

markup = '<div class="stage"><div class="row">' + ''.join(
    f'<div class="{name}"><div class="ink"></div></div>' for name in ("first", "second", "third")
) + '</div><input type="checkbox" aria-label="Toggle"/></div>'
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px;height:96px}
.first,.second,.third {box-sizing:border-box;display:flex;flex-direction:column;width:96px;height:96px;background:white}
.ink {height:32px;background:blue}
@layer low, high;
@layer low {.first {padding-left:19px}}
@layer high {.first {padding:13px;padding-left:revert-layer}}
.second {border:8px solid red;border-left:revert}
.third .ink {--bad:solid;width:13px;width:var(--bad)}
.stage:has(:checked) .first {padding-left:revert}
.stage:has(:checked) .second {border:revert}
.stage:has(:checked) .third .ink {--bad:52px}
"""
Triplet("target/css-rollback", markup, css, external=True).run()
