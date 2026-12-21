"""Compare preferred widths, flex bases and intrinsic tracks on both Rust hosts."""
from paint_triplet import Triplet

content = '<div class="part"></div><div class="part"></div>'
markup = f"""<div class="stage"><div class="row"><div class="width"><div class="box">{content}</div></div><div class="flex"><div class="box">{content}</div></div><div class="grid"><div class="box">{content}</div><div class="end"></div></div></div><input type="checkbox" aria-label="Toggle"/></div>"""
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px}
.width,.flex,.grid {width:96px;height:96px;background:#ddd}
.box {display:flex;flex-wrap:wrap;background:#3270cc;height:96px}
.part {flex:none;width:36px;height:24px;background:#ffc060}
.width>.box {width:min-content}
.flex {display:flex}
.flex>.box {flex:0 0 max-content;height:min-content}
.grid {display:grid;grid-template-columns:fit-content(48px) 1fr}
.end {background:#362055}
.stage:has(:checked) .width>.box {width:fit-content}
.stage:has(:checked) .flex>.box {flex-basis:min-content;height:max-content}
.stage:has(:checked) .grid {grid-template-columns:minmax(min-content,max-content) 1fr}
"""

fixture = Triplet('target/css-intrinsic', markup, css)

if __name__ == "__main__":
    fixture.run()
