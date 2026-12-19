# Native CSS motion checks

Run from the repository root in PowerShell with a matching local Ruvis checkout. Use the test Python environment with Pillow, Playwright and Chrome. Build the CLI with both script engines for the full matrix. Set RUVUE_ANGLE_DIR to the ANGLE libraries for the desktop check.

```powershell
$env:RUVIS_PATH = (Resolve-Path ../Ruvis/crates/ruvis).Path
$cli = (Get-Command ruvue).Source
python tools/motion/check.py $cli
python tools/motion/states.py $cli
python tools/motion/window.py $cli
./tools/motion/watch.ps1 -Binary $cli
python tools/motion/paint.py $cli
```

Run each check independently and inspect its exit status. The paint comparison intentionally exits nonzero on any RGB difference. See [validation notes](../../docs/css-motion-plan.zh-CN.md). Keep target/motion-paint/report.json and both sets of PNGs. The window probe records actual timestamps in target/motion-window. Compare the selected renderer and fallback indicator as well as the angles. The watch test uses the Windows process audit and changes a temporary copy of the Rust example.
