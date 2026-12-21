"""Compare dimensioned CSS math with Chrome before, during and after activation."""
from paint_triplet import Triplet

markup = """<div class="stage"><div class="row"><div class="slot"><div class="a"></div></div><div class="slot"><div class="b"></div></div><div class="slot"><div class="c"></div></div></div><input type="checkbox" aria-label="Toggle"/></div>"""
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;--unit:12px;background:white}
.row {display:flex;gap:8px}
.slot {width:96px;height:96px;background:#ddd}
.a {background:red;width:hypot(36px,48px);height:calc(abs(-4) * var(--unit))}
.b {background:blue;width:mod(-16px,80px);height:calc(sin(90deg) * 5 * var(--unit))}
.c {background:green;width:calc(pow(2,3) * 8px);height:calc(log(8,2) * var(--unit))}
.stage:has(:checked) {--unit:8px}
.stage:has(:checked) .a {width:calc(sqrt(16) * var(--unit))}
.stage:has(:checked) .b {width:rem(100px,72px)}
.stage:has(:checked) .c {width:calc(cos(0turn) * 44px)}
"""

fixture = Triplet('target/css-static-math', markup, css)

if __name__ == "__main__":
    fixture.run()
