"""A literal Ruvue component. All cells, rules and bindings are in source."""
import hashlib
import json
from pathlib import Path

COLS = 40
TILE_W, TILE_H = 44, 24
HEAD = 72
PALETTE = ("#517FF5", "#41C6B2", "#43AFE5", "#90A4F9", "#F8AA66", "#EF806F")
MODEL = """<script lang="rust">
struct State { first: String, rest: String, bright: bool }
fn init() -> State { State { first: "A".into(), rest: "A".into(), bright: false } }
impl State {
    fn one(&mut self) {
        self.first = if self.first == "A" { "B" } else { "A" }.into();
    }
    fn batch(&mut self) {
        self.one();
        self.rest = self.first.clone();
    }
    fn tone(&mut self) { self.bright = !self.bright; }
}
</script>
"""

BASE = """
.wall { display:flex; flex-direction:column; background:#0A1529; }
.toolbar { display:flex; flex-direction:row; flex:none; align-items:center; height:72px; background:#111F37; }
.action { width:108px; height:36px; margin-left:12px; border-radius:6px;
          background:#263C60; color:#F4F8FF; font-size:14px; }
.action:active { background:#3366CD; }
.title { margin-left:32px; color:#EFF6FF; font-size:20px; font-weight:600; }
.meta { margin-left:18px; color:#9AB5DA; font-size:14px; }
.row { display:flex; flex-direction:row; flex:none; height:24px; }
.tile { display:flex; flex:none; flex-direction:row; align-items:center; }
.tile.bright { background:#365581; }
.spark { display:flex; flex-direction:row; align-items:flex-end; }
.row .tile .label { color:#D4E2F9; }
.row .tile.bright .label { color:#FFFFFF; }
"""


def height(i, j):
    return 3 + (i * (7 + 2 * j) + (i // 17) * 3 + j * 5) % 13


def shade(i):
    return PALETTE[((i // 5) + i // 79 + 2 * (i // COLS)) % len(PALETTE)]


def generate(folder: Path, rows: int, *, mode="wall"):
    if mode not in ("wall", "short", "shared"):
        raise ValueError(mode)
    detailed = mode == "wall"

    def classes(common, unique):
        return common if mode == "shared" else f"{common} {unique}"
    if not 1 <= rows <= 128:
        raise ValueError("rows must be in 1..128")
    folder.mkdir(parents=True, exist_ok=True)
    count = COLS * rows
    w, h = COLS * TILE_W, HEAD + TILE_H * rows
    template = [f'<template>\n  <window width="{w}px" height="{h}px" class="wall">',
                '    <div class="toolbar">',
                '      <button class="action" @click="one()">One cell</button>',
                '      <button class="action" @click="batch()">All labels</button>',
                '      <button class="action" @click="tone()">All styles</button>',
                '      <text class="title">Ruvue   /   Signal matrix</text>',
                f'      <text class="meta">{count:,} cells    ·    Native Rust    ·    {w} × {h}</text>',
                '    </div>']
    css = [BASE]
    emitted = set()
    for row in range(rows):
        template.append('    <div class="row">')
        for col in range(COLS):
            i = row * COLS + col
            binding = "first" if not i else "rest"
            color = shade(i)
            bars = [f"s{height(i, j)}_{color[1:]}" for j in range(4)]
            names = [classes(f"bar {name}", f"bar{i}_{j}") for j, name in enumerate(bars)]
            cell = classes("tile", f"cell{i}")
            label = classes("label", f"code{i}")
            group = classes("spark", f"group{i}")
            template.extend([
                f'      <div class="{cell}" :class="{{ bright: bright }}">',
                f'        <text class="{label}">{{{{ {binding} }}}}</text>',
                f'        <div class="{group}">',
                *[f'          <div class="{name}"/>' for name in names],
                '        </div>', '      </div>'])
            props = {
                f"cell{i}" if detailed else "tile":
                    "width:42px; height:22px; margin:1px; background:#192B48; border-radius:3px;",
                f"code{i}" if detailed else "label":
                    "width:15px; margin-left:3px; font-size:11px; font-weight:600;",
                f"group{i}" if detailed else "spark": "width:22px; height:16px;",
            }
            for j, common in enumerate(bars):
                name = f"bar{i}_{j}" if detailed else common
                props[name] = (f"width:4px; height:{height(i, j)}px; margin-right:1px; "
                               f"background:{color}; border-radius:1px;")
            for name, body in props.items():
                if name not in emitted:
                    css.append(f'.{name} {{ {body} }}')
                    emitted.add(name)
        template.append('    </div>')
    template.append("  </window>\n</template>")
    template = "\n".join(template)
    css = "\n".join(css)
    source = (MODEL + template + "\n<style scoped>\n" + css + "\n</style>\n").encode()
    (folder / "src").mkdir(exist_ok=True)
    (folder / "src/App.rv").write_bytes(source)
    meta = dict(rows=rows, cols=COLS, width=w, height=h, cells=count, nodes=7 + rows + count * 7,
                rules=css.count("{"), bindings=count * 2, template_bytes=len(template.encode()),
                css_bytes=len(css.encode()), source_bytes=len(source), mode=mode,
                template_sha256=hashlib.sha256(template.encode()).hexdigest(),
                css_sha256=hashlib.sha256(css.encode()).hexdigest(),
                sha256=hashlib.sha256(source).hexdigest())
    (folder / "input.json").write_text(json.dumps(meta, indent=2), encoding="utf8")
    return meta
