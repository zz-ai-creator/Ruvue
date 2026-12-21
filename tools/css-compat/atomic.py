"""Atomic line layout, grid resets and inherited language selectors on both Rust hosts."""
from paint_triplet import Triplet

markup = """<div class="stage"><div class="row"><div class="line"><div class="a"></div><div class="b"></div><div class="c"></div></div><div class="grid"><div class="a"></div><div class="b"></div><div class="c"></div></div><div class="flags" lang="en-GB"><div class="a"></div></div></div><input type="checkbox" aria-label="Toggle"/></div>"""
css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white}
.row {display:flex;gap:8px}
.line,.grid,.flags {width:96px;height:96px;background:#ddd}
.a {background:red}
.b {background:blue}
.c {background:green}
.line>.a {display:inline-block;width:36px;height:32px}
.line>.b {display:inline-flex;width:60px;height:32px}
.line>.c {display:inline-grid;width:40px;height:32px}
.grid {display:grid;grid:32px 64px / 32px 64px}
.flags {display:flex}
.flags .a:lang(en) {width:32px;height:32px}
.stage:has(:checked) .line>.a {width:48px}
.stage:has(:checked) .grid {grid-template:48px 48px / 48px 48px}
.stage:has(:checked) .flags .a {height:64px}
"""
Triplet("target/css-atomic", markup, css).run()
