# Native CSS motion checks

Run from the repository root in PowerShell. Leave `RUVIS_PATH` unset to check the registry renderer. Use the test Python environment with Pillow, Playwright and Chrome. Build the CLI with both script engines for the full matrix. Set RUVUE_ANGLE_DIR to the ANGLE libraries for the desktop check.

```powershell
$cli = (Get-Command ruvue).Source
python tools/motion/browser.py
python tools/motion/document.py $cli
python tools/motion/release.py $cli
python tools/motion/check.py $cli
python tools/motion/states.py $cli
python tools/motion/window.py $cli
./tools/motion/watch.ps1 -Binary $cli
python tools/motion/paint.py $cli
python tools/motion/gradient.py $cli
python tools/motion/transitions.py $cli
```

Run each check independently and inspect its exit status. The paint comparison intentionally exits nonzero on any RGB difference. See [validation notes](../../docs/css-motion-plan.zh-CN.md). Keep target/motion-paint/report.json and both sets of PNGs. The window probe records actual timestamps in target/motion-window. The probe checks the selected renderer, fallback indicator, shared trajectory timestamps, unwrapped angle, pulse segment, opacity, scale and transition reversal. The browser test reads the CSS in the example, seeks real animations and measures the shortened reverse duration. The document and release tests require distinct binaries for a Rust view and a script-free static template. Setting RUVUE_DEV_HOST=off alone does not change the Rust view host. Run release.py again with RUVIS_PATH unset to check the registry renderer. The watch test uses the Windows process audit and changes a temporary copy of the Rust example.

`python tools/motion/transitions.py <cli>` compares measured width transitions with Chrome at 0, 200, 500 and 1000 ms. It checks shorthand overrides, longhand-only timing and cancellation via `transition-property: none` on both renderer paths. Run once with the default registry and once with `RUVIS_PATH` set to the candidate.

`check.py` runs the five host configurations twice. The default CSS compositor path compares sampled RGB values with Chrome, using five stable frames. The `RUVUE_ANIMATED_OPACITY=native` process setting retains the native opacity rounding contract. Both passes compare full frames across hosts. `gradient.py` checks 96×32 CSS backgrounds without a solid base color at six times, including the two sides of the discrete midpoint. It requires exact RGB throughout all five bars.

After the renderer is published, run `python tools/motion/cold.py <cli> <unused-external-directory>`. This uses a fresh Cargo home and host cache, compiles the desktop and GLES features, verifies downloaded registry archives against Cargo.lock, and renders a Rust motion example at two times.
