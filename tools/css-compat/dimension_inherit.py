"""Check computed lengths, percentage bases and inherited constraints after restyling."""
from paint_triplet import Triplet

markup = '<div class="stage"><div class="row">' + ''.join(
    f'<div class="slot"><div class="{name}"><div class="ink"></div></div></div>'
    for name in ("first", "second", "third")
) + '</div><input type="checkbox" aria-label="Toggle"/></div>'
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px;height:96px;background:white}
.slot {width:96px;height:96px;display:block}
.slot > div {display:block;font-size:16px;height:96px}
.ink {background:blue;font-size:8px;height:64px}
.first {width:4em}
.second {width:50%}
.first .ink,.second .ink {width:75vw;inline-size:inherit}
.third {width:96px;min-width:3em}
.third .ink {width:8px;min-inline-size:inherit}
.stage:has(:checked) .slot > div {font-size:12px}
.stage:has(:checked) .second {width:75%}
"""

fixture = Triplet('target/css-dimension-inherit', markup, css)

if __name__ == "__main__":
    fixture.run()
