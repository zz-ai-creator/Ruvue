"""Compare visible line counts and retain the original glyph raster differences."""
from paint_triplet import Triplet

markup = """<div class="stage" lang="en"><div class="row"><p>X<span lang="en-US" class="split">ABCDEFGHIJKLMN</span></p><p>X<span lang="ja" class="strict">abcdefghijklmn</span></p><p>X<span lang="en" class="space">a a a a a</span></p></div><input type="checkbox" aria-label="Toggle"/></div>"""
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px}
p {margin:0;width:96px;height:96px;font-family:Consolas,monospace;font-size:16px;line-height:24px;color:black;overflow:hidden}
.split {word-break:break-all}
.strict {line-break:strict;overflow-wrap:anywhere}
.space {word-spacing:12px}
.stage:has(:checked) .split {word-break:normal}
.stage:has(:checked) .strict {overflow-wrap:normal}
.stage:has(:checked) .space {word-spacing:normal}
"""


def lines(name, image):
    counts = []
    for x in (0,104,208):
        occupied = [image.crop((x, y, x+96, y+24)).convert("L").getextrema()[0] < 160
                    for y in range(0,96,24)]
        counts.append(sum(occupied))
    print(name, counts)
    assert counts == ([1,1,1] if name == "changed" else [2,2,2])


Triplet("target/css-run-paragraphs",markup,css,check_layout=lines).run()
