"""Create the large UI used by the RVUI binary benchmark."""
import argparse
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("folder", type=Path)
parser.add_argument("--rows", type=int, default=1000)
args = parser.parse_args()
args.folder.mkdir(parents=True, exist_ok=True)
rows = "".join(
    f'<div class="row"><text>Record {i:04} · {{{{ state }}}}</text>'
    f'<button @click="add()">Add {i:04}</button></div>\n'
    for i in range(args.rows)
)
source = """<script lang="rust">
type State=i32;
fn add(n:&mut State){*n+=1;}
</script>
<template><window title="RV Explorer" width="820px" height="540px"><div class="list">
""" + rows + """</div></window></template>
<style>
.list {display:flex;flex-direction:column;overflow:scroll;height:500px;}
.row {display:flex;flex-direction:row;gap:8px;height:32px;flex-shrink:0;}
button {width:110px;background:#334455;color:#ffffff;}
button:hover {background:#445566;}
</style>"""
with (args.folder / "App.rv").open("x", encoding="utf8") as f:
    f.write(source)
