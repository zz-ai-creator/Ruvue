"""Verify plain Rust click default actions and the actual host execution modes."""
import json
import sys
from pathlib import Path

from native_hosts import NativeHosts

cli = Path(sys.argv[1]).resolve()
out = Path(__file__).resolve().parents[2] / "target/css-plain-click"
out.mkdir(exist_ok=True, parents=True)
(out / "App.rv").write_text("""<template><window width="320px" height="160px">
<div :data-theme="dark ? 'dark' : 'light'"><button @click="toggle()">Switch</button></div>
</window></template>
<script lang="rust">
#[derive(Default)]
struct State { dark: bool }
impl State { fn toggle(&mut self) { self.dark = !self.dark; } }
</script>
<style>body{margin:0}button{width:80px;height:32px}
[data-theme=dark] button {width:120px}</style>""", encoding="utf8")
steps = []
for action, width in [(None, 80), ({"click":"Switch"}, 120), ({"key":"Enter"}, 80), ({"key":"Space"}, 120)]:
    if action:
        steps.extend([action, {"assertFocused":"Switch"}])
    steps.append({"assertBounds":{"label":"Switch", "width":width, "tolerance":0}})
(out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
hosts = NativeHosts()
for mode in ("required", "off"):
    result = hosts.run(cli, out, mode)
    if result.returncode:
        raise RuntimeError((result.stdout + result.stderr)[:1400])
    print(mode, "pointer, Enter, Space and live theme passed")
