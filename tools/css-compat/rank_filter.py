"""Compare filtered sibling ranks inside relational selectors on both hosts and Chrome."""
from paint_triplet import Triplet

markup = """<div class="stage"><div class="row"><div class="a"></div><div class="b"></div><div class="c"></div></div><input type="checkbox" aria-label="Toggle"/></div>"""
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px}
.a,.b,.c {width:96px;height:96px;background:#ddd}
.stage:has(> .row:nth-last-child(1 of .row, input:checked)) .a {background:red}
.stage:has(.row:nth-last-child(2 of div, .row, input:checked)) .b {background:green}
.stage:has(>input:nth-child(1 of input:checked, .missing)) .c {background:blue}
"""
Triplet("target/css-rank-filter", markup, css).run()
