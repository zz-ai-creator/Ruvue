"""Run the M27 parent/child or root watch probes with compiler and link accounting."""
import argparse
import json
import os
from pathlib import Path
import runpy
import subprocess

root = Path(__file__).resolve().parents[2]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("cli", type=Path)
parser.add_argument("directory", type=Path)
parser.add_argument("--language", choices=["ts", "js"], default="ts")
parser.add_argument("--root", action="store_true")
parser.add_argument("--preview", action="store_true")
parser.add_argument("--resume", action="store_true", help="Validate existing complete probe logs before running missing engines")
args = parser.parse_args()
out = args.directory.resolve()
out.mkdir(parents=True, exist_ok=args.resume)
probe = runpy.run_path(str(root/"tools/check-rust-edits.py"))["PROBE"]
report = runpy.run_path(str(root/"tools/watch-report.py"))["report"]
(out/"probe.rs").write_text(probe, encoding="utf8")
raw = subprocess.check_output(["rustc","--edition=2024","probe.rs","--print","link-args"],cwd=out,encoding="utf8")
linker = json.JSONDecoder().raw_decode(raw[raw.index('"'):])[0]
wrapper = out/"probe.exe"
link = out/"measure-link.exe"
link.write_bytes(wrapper.read_bytes())
shell = Path(os.environ["WINDIR"])/"System32/WindowsPowerShell/v1.0/powershell.exe"
for engine in ("quickjs", "v8"):
    flags = ["-RootScript","-Saves","30"] if args.root else ["-Pure","-Saves","1000","-Payload","90000"]
    flags.extend(["-Language",args.language])
    if args.preview:
        flags.append("-Preview")
    path = out / ("t-Mixed"+engine+"".join(flags)+".log")
    env = dict(os.environ, PSModulePath=str(shell.parent/"Modules"), RUSTC_WRAPPER=str(wrapper), LINK_PROBE=str(link), REAL_LINKER=linker,
               UNIT_LOG=str(out/(engine+".units")))
    if not (args.resume and path.exists()):
        with path.open("wb") as log:
            status = subprocess.run([shell,"-NoProfile","-ExecutionPolicy","Bypass","-File",
                root/"tools/check-rust-watch.ps1","-Binary",args.cli.resolve(),"-Mixed",engine,*flags],
                env=env,stdout=log,stderr=subprocess.STDOUT)
        status.check_returncode()
    # The CLI may print its executable path after PowerShell emitted the
    # identity record. Retain stdout verbatim beside the normalized result.
    raw_log = path.with_suffix(".stdout")
    if not raw_log.exists():
        raw_log.write_bytes(path.read_bytes())
    records = [line for line in raw_log.read_text(encoding="utf-8-sig").splitlines()
               if line.startswith("{") and "evidence" in json.loads(line)]
    if len(records) != 1:
        raise ValueError(f"Expected exactly one process report in {raw_log}")
    path.write_text(records[0]+"\n", encoding="utf8")
    rows, evidence = report(path)
    path.with_suffix(".json").write_text(json.dumps(dict(evidence=evidence,samples=rows),indent=2),encoding="utf8")
