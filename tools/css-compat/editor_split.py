"""Build unchanged copies of generated desktop hosts with explicit Ruvis features."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
import tomllib

host, ruvis, out, target = [Path(arg).resolve() for arg in sys.argv[1:5]]
features = sys.argv[5:]
available = tomllib.loads((ruvis/"crates/ruvis/Cargo.toml").read_text(encoding="utf8"))["features"]
if not features or not set(features) <= available.keys():
    raise ValueError(f"Unknown or missing features: {features}")
out.mkdir(parents=True, exist_ok=False)
for name in ("main.rs", "Cargo.lock"):
    shutil.copyfile(host / name, out / name)
manifest = (host / "Cargo.toml").read_text(encoding="utf8")
package = tomllib.loads(manifest)["package"]["name"]
line, = [s for s in manifest.splitlines() if s.startswith("ruvis=")]
dep = 'ruvis={path=' + json.dumps(str(ruvis/"crates/ruvis")) + ',default-features=false,features=' + json.dumps(features) + '}'
(out/"Cargo.toml").write_text(manifest.replace(line, dep), encoding="utf8")
env = dict(os.environ, CARGO_INCREMENTAL="0", CARGO_NET_OFFLINE="true")
cmd = ["cargo","rustc","--locked","--release","--target-dir",str(target),
       "--bin",package,"--message-format=json"]
start = time.perf_counter()
res = subprocess.run(cmd,env=env,cwd=out,capture_output=True)
duration = time.perf_counter()-start
(out/"cargo.log").write_bytes(res.stderr)
messages = [json.loads(m) for m in res.stdout.splitlines()]
errors = [m["message"]["rendered"] for m in messages
          if m["reason"]=="compiler-message" and m["message"]["level"]=="error"]
(out/"errors.log").write_text("\n".join(errors),encoding="utf8")
built = [m for m in messages if m["reason"]=="compiler-artifact"]
renderer = [m for m in built if m["target"]["name"]=="ruvis"]
report = dict(features=features,seconds=duration,code=res.returncode,errors=len(errors),
              waited_for_lock=b"Blocking waiting for file lock" in res.stderr,
              calls_editor_window="set_editor_window(" in (out/"main.rs").read_text(encoding="utf8"),
              source=hashlib.sha256((host/"main.rs").read_bytes()).hexdigest(),
              built=[m["target"]["name"] for m in built if not m["fresh"]],
              renderer=[(m["package_id"],m["features"]) for m in renderer])
if res.returncode==0:
    exe, = [m["executable"] for m in built if m["target"]["name"]==package]
    assert len(renderer)==1 and set(features)<=set(renderer[0]["features"])
    shutil.copyfile(exe,out/"app.exe")
    report["bytes"]=(out/"app.exe").stat().st_size
(out/"result.json").write_text(json.dumps(report,indent=2),encoding="utf8")
print(report["code"],report.get("bytes"),round(duration,2),report["errors"])
sys.exit(res.returncode)
