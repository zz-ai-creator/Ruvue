"""Pair Release executables in ABBA order. Discard 32 warmup frames per window."""
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys


def collect(folder, cpu):
    env = dict(os.environ)
    env.pop("RA21_CPU", None)
    if cpu:
        env["RA21_CPU"] = "1"
    exe, = folder.glob("*.exe")
    output = subprocess.check_output([exe], cwd=folder, env=env, timeout=60)
    line, = [s for s in output.splitlines() if s.startswith(b"WINDOW ")]
    device, frames = json.loads(line[7:])
    assert bool(device) != cpu and [f[0] for f in frames] == list(range(1, 161))
    return device or "CPU", frames[32:]


def report(frames):
    result = {}
    for i, name in enumerate(("opacity", "color")):
        rows = [f for f in frames if (f[0]-1) % 4 // 2 == i]
        data = {"n": len(rows), "partial_present": sum(f[10] for f in rows)}
        for key, index in zip(("sync", "allocated_bytes", "callback", "present", "paint",
                               "swap", "vk_present", "wake_to_callback", "pixels"), range(1,10)):
            values = sorted(f[index][2] if index == 9 else f[index] for f in rows if f[index] is not None)
            if values:
                scale = 1 if index in (2,9) else 1e6
                data[key] = [round(v/scale,5) for v in (median(values), values[(95*len(values)-1)//100])]
        result[name] = data
    return result


if __name__ == "__main__":
    before, after, dest = [Path(p).resolve() for p in sys.argv[1:]]
    from contextlib import ExitStack
    from meter_stage import lock_inputs
    with ExitStack() as stack:
        lock_inputs(stack, before.parent, after.parent)
        if before == after:
            raise ValueError("expected separate baseline and candidate directories")
        import hashlib
        results = {"sha256": [hashlib.sha256(next(p.glob("*.exe")).read_bytes()).hexdigest()
                              for p in (before, after)]}
        for cpu in (False, True):
            groups = {before: [], after: []}
            devices = set()
            for folder in (before,after,after,before)*2:
                device, frames = collect(folder,cpu)
                devices.add(device)
                groups[folder].extend(frames)
            device, = devices
            results[device] = {name: report(groups[p]) for name,p in zip(("before","after"),groups)}
        dest.write_text(json.dumps(results,indent=2)+"\n", encoding="utf8")
