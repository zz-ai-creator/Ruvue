# Native CSS motion checks

Run from the repository root in PowerShell. Use `RUVIS_PATH` to select a verified renderer checkout. The local developer copy in `../Ruvis-current` takes precedence over the historical Git fallback. Use the test Python environment with Pillow, Playwright and Chrome. Build the CLI with both script engines for the full matrix. The window probe defaults to CPU. On Windows use `--renderer software gpu` to exercise both CPU and hardware-accelerated GPU presentation.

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

Run each check independently and inspect its exit status. The paint comparison intentionally exits nonzero on any RGB difference. See [motion support](../../docs/css-motion.md). Keep target/motion-paint/report.json and both sets of PNGs. The window probe records actual timestamps in target/motion-window. The probe checks the selected renderer, fallback indicator, shared trajectory timestamps, unwrapped angle, pulse segment, opacity, scale and transition reversal. The browser test reads the CSS in the example, seeks real animations and measures the shortened reverse duration. The document and release tests require distinct binaries for a Rust view and a script-free static template. Setting RUVUE_DEV_HOST=off alone does not change the Rust view host. Use a checkout without the adjacent developer snapshot for the pinned Git fallback. The watch test uses the Windows process audit and changes a temporary copy of the Rust example.

`python tools/motion/transitions.py <cli>` compares measured width transitions with Chrome at 0, 200, 500 and 1000 ms. It checks shorthand overrides, longhand-only timing and cancellation via `transition-property: none` on both renderer paths. Run against the pinned source and again with `RUVIS_PATH` set to the candidate.

`check.py` runs the five host configurations twice. The default CSS compositor path compares sampled RGB values with Chrome, using five stable frames. The `RUVUE_ANIMATED_OPACITY=native` process setting retains the native opacity rounding contract. Both passes compare full frames across hosts. `gradient.py` checks 96×32 CSS backgrounds without a solid base color at six times, including the two sides of the discrete midpoint. It requires exact RGB throughout all five bars.

For an isolated dependency check, run `python tools/motion/cold.py <cli> <unused-external-directory>`. This uses a fresh Cargo home and host cache, checks both generated lockfiles, and renders a Rust motion example at two times on the CPU. With a verified local renderer on Windows, add `--renderer gpu` to check the Ruvis GPU build as well. A clean checkout without the developer snapshot uses the pinned Git source for the software check.
