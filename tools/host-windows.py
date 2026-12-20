"""Windows desktop acceptance. Usage: python tools/host-windows.py CLI [Ruvis checkout] [legacy checkout]."""
import json
import os
from pathlib import Path
import subprocess
import sys

cli = Path(sys.argv[1]).resolve()
shell = Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe"
os.environ.pop("RUVIS_PATH", None)
out = Path("target/window-acceptance")
out.mkdir(exist_ok=True, parents=True)
rust = Path("examples/host-api/Windows.rv")
ts = rust.with_name("WindowsScript.rv")
js = out / "Javascript.rv"
js.write_text(ts.read_text().replace('lang="ts"', 'lang="js"'), encoding="utf8")
for mode in ["registry"] + ["events", "legacy"][:len(sys.argv)-2]:
    for lang, entry, engine in [("rust", rust, "native")] + [
        (name, path, vm) for name, path in [("ts", ts), ("js", js)] for vm in ["quickjs", "v8"]
    ]:
        case = f"{mode}-{lang}-{engine}"
        print(case, flush=True)
        cmd = [cli, "build", entry, "--engine", engine, "--json"]
        if mode != "registry":
            cmd.extend(["--ruvis-path", sys.argv[2 if mode == "events" else 3]])
        result = subprocess.run(cmd, capture_output=True)
        (out / f"{case}.json").write_bytes(result.stdout)
        if result.returncode:
            sys.exit(result.stderr.decode(errors="replace") + str(json.loads(result.stdout)["diagnostics"])[:1200])
        binary = json.loads(result.stdout)["executable"]
        command = [shell, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
                   "tools/host-windows.ps1", "-Binary", binary]
        if mode == "legacy":
            command.append("-Legacy")
        subprocess.run(command, check=True, timeout=180)
