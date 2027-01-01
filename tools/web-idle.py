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
<script lang="rust">
#[derive(Default)]
struct State { status:String }
impl State {
    fn mounted(&mut self, tasks:&mut Tasks<Self>) {
        tasks.set_timeout_action("probe",50,"probe").unwrap();
        let host=tasks.host().clone();
        tasks.after("close",1600,move |_|{host.browser_window().unwrap().destroy().unwrap();}).unwrap();
    }
    fn probe(&mut self,tasks:&mut Tasks<Self>){
        let doc=tasks.host().document();
        let window=doc.default_view();
        let timing=window.observe_performance(true,false).unwrap();
        let layout=doc.get_element_by_id("probe").unwrap().observe(app::ObservationKind::Resize).unwrap();
        let frame=window.request_animation_frame().unwrap();
        window.mark("probe");
        tasks.on_web_ready("read",&[],move |s|{
            if !timing.take_records().is_empty(){ eprintln!("probe-performance"); }
            if layout.take_record().is_some(){ eprintln!("probe-layout"); s.status="ready".into(); }
            if window.take_animation_frame(&frame).is_some(){ eprintln!("probe-frame"); }
        }).unwrap();
    }
}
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
    for marker in ("probe-layout","probe-frame","probe-performance"):
        assert any(marker in line for line in result.stderr.splitlines()), result.stderr
    stable = [f for f in frames if 400 < f["elapsedMs"] < 1400]
    assert not any(f["worker"]["events"] or f["wakes"] for f in stable), stable
    assert len(stable)<5, stable
    # Two explicit timeouts and one or two batches for frame/layout.
    # Shutdown may close before publishing the final batch.
    events = sum(frame["worker"]["events"] for frame in frames)
    assert 2 <= events <= 8, (engine, events)
    print(engine, len(stable),"stable frames,",len(frames), "desktop frames,", events, "worker events in 1600 ms")


with tempfile.TemporaryDirectory() as folder:
    entry = Path(folder) / "Idle.rv"
    entry.write_text(SOURCE, encoding="utf-8")
    check(Path(sys.argv[1]).resolve(), "native", entry)
