"""Windows desktop acceptance. Usage: python tools/host-windows.py CLI [Ruvis checkout]."""
import json
import os
from pathlib import Path
import subprocess
import sys
import window_lifecycle

cli = Path(sys.argv[1]).resolve()
shell = Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe"
os.environ.pop("RUVIS_PATH", None)
out = Path("target/window-acceptance")
out.mkdir(exist_ok=True, parents=True)
window_lifecycle.run(cli)
rust = Path("examples/host-api/Windows.rv")
for mode in ["registry"] + ["events"][:len(sys.argv)-2]:
    for lang, entry, engine in [("rust", rust, "native")]:

        case = f"{mode}-{lang}-{engine}"
        print(case, flush=True)
        cmd = [cli, "build", entry, "--engine", engine, "--json"]
        if mode != "registry":
            cmd.extend(["--ruvis-path", sys.argv[2]])
        result = subprocess.run(cmd, capture_output=True)
        (out / f"{case}.json").write_bytes(result.stdout)
        if result.returncode:
            sys.exit(result.stderr.decode(errors="replace") + str(json.loads(result.stdout)["diagnostics"])[:1200])
        binary = json.loads(result.stdout)["executable"]
        command = [shell, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
                   "tools/host-windows.ps1", "-Binary", binary]
        subprocess.run(command, check=True, timeout=180)
        subprocess.run([*command, "-ShellTest"], check=True, timeout=90)
