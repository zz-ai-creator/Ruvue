"""Record actual render times and validate unwrapped angles, not a nominal 60 Hz."""
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import sys

root = Path(__file__).resolve().parents[2]
cli = Path(sys.argv[1]).resolve()
for renderer in ("software","gles"):
    folder = root / "target/motion-window" / renderer
    folder.mkdir(exist_ok=True,parents=True)
    env = dict(os.environ, RUVUE_DESKTOP_PROBE="motion", RUVUE_OUTPUT_DIR=str(folder))
    job = subprocess.run([cli,"build",root/"examples/motion/App.rv","--renderer",renderer,"--json"],cwd=folder,env=env,capture_output=True)
    (folder/"build.json").write_bytes(job.stdout)
    if job.returncode:
        raise RuntimeError((job.stdout+job.stderr).decode(errors="replace")[:1300])
    result=json.loads(job.stdout)
    assert result["desktopProbe"] and not result["requiresVm"]
    with (folder/"frames.jsonl").open("wb") as log:
        subprocess.run([result["executable"],"--desktop-probe"],stdout=log,cwd=folder,env=env,timeout=60,check=True)
    frames = [json.loads(l) for l in (folder/"frames.jsonl").read_text().splitlines() if l.startswith("{")]
    assert len(frames)>=65
    elapsed=[]
    for frame in frames:
        assert not frame["fallback"] and bool(frame["renderer"])==(renderer=="gles")
        rotation=next(s for s in frame["samples"] if s["property"]=="Rotate")
        t=rotation["elapsedNs"]
        elapsed.append(t)
        expected=t%1000000000/1000000000*math.tau
        actual=float(rotation["value"][7:-1])
        assert abs(actual-expected)<1e-5, (frame,expected)
    assert elapsed==sorted(elapsed) and len(set(elapsed))>32
    gaps=sorted((r["presentedNs"]-l["presentedNs"])/1e6 for l,r in zip(frames,frames[1:]))
    print(renderer,frames[-1]["renderer"],len(frames),"frame interval ms",statistics.median(gaps),gaps[math.ceil(len(gaps)*.95)-1],flush=True)
