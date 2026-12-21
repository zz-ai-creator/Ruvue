"""Invalid winning declarations reset their own paint without reviving earlier values."""
from paint_triplet import Triplet

markup = """<div class="stage"><div class="row"><div class="a"></div><div class="b"></div><div class="c"></div></div><input type="checkbox" aria-label="Toggle"/></div>"""
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px}
.a,.b,.c {box-sizing:border-box;width:96px;height:96px;background:blue;color:lime;overflow:hidden}
.a {border:8px solid red;background:scroll no-repeat linear-gradient(blue,blue) lime}
.b {border:8px solid red;background:linear-gradient(red,red);box-shadow:inset 0 0 0 8px lime}
.c {background-color:lime;background-image:linear-gradient(red,red)}
.stage:has(:checked) .a {--cycle:var(--cycle);border:var(--cycle);background:no-repeat}
.stage:has(:checked) .b {--empty: ;border-width:var(--missing);border-color:var(--empty,red);box-shadow:var(--missing);background:blue scroll no-repeat}
.stage:has(:checked) .c {background-image:var(--missing)}
"""

fixture = Triplet('target/css-paint-reset', markup, css, external=True)

if __name__ == "__main__":
    fixture.run()
