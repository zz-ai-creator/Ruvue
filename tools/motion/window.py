"""Record actual render times and validate unwrapped angles, not a nominal 60 Hz."""
import argparse
import ast
import json
import math
import os
from pathlib import Path
import statistics
import subprocess

root = Path(__file__).resolve().parents[2]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("cli", type=Path)
parser.add_argument("--renderer", choices=["software", "gpu"], nargs="+", default=["software"])
args = parser.parse_args()
if len(set(args.renderer)) != len(args.renderer) or ("gpu" in args.renderer and os.name != "nt"):
    parser.error("select distinct renderers, with GPU available on Windows only")
cli = args.cli.resolve()
for renderer in args.renderer:
    folder = root / "target/motion-window" / renderer
    folder.mkdir(exist_ok=True,parents=True)
    env = dict(os.environ, RUVUE_DESKTOP_PROBE="motion", RUVUE_OUTPUT_DIR=str(folder))
    job = subprocess.run([cli,"build",root/"examples/motion/App.rv","--renderer",renderer,"--json"],cwd=folder,env=env,capture_output=True)
    (folder/"build.json").write_bytes(job.stdout)
    if job.returncode:
        raise RuntimeError((job.stdout+job.stderr).decode(errors="replace")[:1300])
    result=json.loads(job.stdout)
    assert result["requestedRenderer"] == renderer and result["desktopProbe"] and not result["requiresVm"]
    with (folder/"frames.jsonl").open("wb") as log:
        subprocess.run([result["executable"],"--desktop-probe"],stdout=log,cwd=folder,env=env,timeout=60,check=True)
    frames = [json.loads(l) for l in (folder/"frames.jsonl").read_text().splitlines() if l.startswith("{")]
    assert len(frames)>=65
    elapsed=[]
    for frame in frames:
        assert not frame["fallback"]
        if renderer == "gpu":
            assert isinstance(frame["renderer"], str) and frame["renderer"].strip()
        else:
            assert frame["renderer"] is None
        samples = {(s["name"], s["property"]): s for s in frame["samples"]}
        assert len(samples) == len(frame["samples"]) == 5
        rotation = samples["spin","Rotate"]
        t=rotation["elapsedNs"]
        elapsed.append(t)
        expected=t%1000000000/1000000000*math.tau
        actual=float(rotation["value"][7:-1])
        assert abs(actual-expected)<1e-5, (frame,expected)
        # The renderer retires finite tracks after the first frame at or
        # beyond their end, retaining that final sample.
        zoom_fraction = min(t / 200_000_000, 1)
        for name, duration in [("pulse", 10**9), ("fade", 10**9), ("zoom", 200_000_000)]:
            opacity = samples[name, "Opacity"]
            assert min(opacity["elapsedNs"], duration) == min(t, duration), frame
            u = min(t / duration, 1)
            if name == "pulse":
                u = u / 0.3 if u < 0.3 else (1 - u) / 0.7
                assert opacity["segment"] == int(t >= 300_000_000)
            assert abs(float(opacity["value"][7:-1]) - u) < 1e-6, frame
        scale = samples["zoom", "Scale"]
        assert scale["elapsedNs"] == samples["zoom", "Opacity"]["elapsedNs"]
        pair = ast.literal_eval(scale["value"][5:-1])
        assert len(pair) == 2 and all(abs(v - (0.8 + 0.2*zoom_fraction)) < 1e-6 for v in pair), frame
    assert elapsed[-1] >= 1_250_000_000
    transitions = [frame["transition"] for frame in frames if frame["transition"]]
    forward = [s for s in transitions if s["factor"] == 1]
    reverse = [s for s in transitions if s["factor"] < 1]
    assert forward and reverse and reverse[-1]["ended"], transitions
    assert forward[-1]["elapsedNs"] >= 80_000_000
    assert forward[-1]["elapsedNs"] <= reverse[0]["factor"] * 200_000_000
    for s in transitions:
        progress = s["elapsedNs"] / 200_000_000
        fraction = min(1, progress) if s["factor"] == 1 else max(0, s["factor"] - progress)
        assert abs(s["x"] - 20 * fraction) < 1e-5, s
    print(renderer, "reverse from px", 20 * reverse[0]["factor"], "to", reverse[-1]["x"])
    assert elapsed==sorted(elapsed) and len(set(elapsed))>32
    gaps=sorted((r["presentedNs"]-l["presentedNs"])/1e6 for l,r in zip(frames,frames[1:]))
    print(renderer,frames[-1]["renderer"],len(frames),"frame interval ms",statistics.median(gaps),gaps[math.ceil(len(gaps)*.95)-1],flush=True)
