"""Check native desktop Web subscriptions without a repeating application clock."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


SOURCE = '''<template>
<window title="Web idle test" width="260px" height="120px">
<text id="probe">{{ status }}</text>
</window>
</template>
<script setup lang="ts">
import { currentWindow, document } from "ruvue/host"
import { setTimeout } from "ruvue/timers"
const status=ref("start")
const view=document.defaultView
view.addEventListener("resize",()=>{})
setTimeout(()=>{
  const el=document.getElementById("probe")
  const observer=new view.ResizeObserver(()=>{status.value="ready"})
  observer.observe(el)
  view.requestAnimationFrame(()=>{status.value="ready"})
},50)
setTimeout(()=>currentWindow("close"),1600)
</script>'''


def check(cli, engine, entry):
    result = subprocess.run(
        [cli, "run", entry, "--engine", engine, "--json"],
        capture_output=True, encoding="utf-8", timeout=300,
        env=dict(os.environ, RUVUE_FRAME_TRACE="1"),
    )
    if result.returncode:
        raise RuntimeError(result.stdout + result.stderr)
    frames = [json.loads(line) for line in result.stderr.splitlines()
              if line.startswith("{") and '"ruvue.frame"' in line]
    assert frames, result.stderr
    # Two explicit timeouts and one or two batches for frame/layout.
    # Shutdown may close before publishing the final batch.
    events = sum(frame["worker"]["events"] for frame in frames)
    assert 2 <= events <= 8, (engine, events)
    print(engine, len(frames), "desktop frames,", events, "worker events in 1600 ms")


with tempfile.TemporaryDirectory() as folder:
    entry = Path(folder) / "Idle.rv"
    entry.write_text(SOURCE, encoding="utf-8")
    for engine in ("quickjs", "v8"):
        check(Path(sys.argv[1]).resolve(), engine, entry)
