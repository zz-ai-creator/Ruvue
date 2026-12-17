# M9-9 · Ruvis application acceptance

English · [Chinese (Simplified)](m9-acceptance.zh-CN.md) · [M9](m9.md)

**Windows x86-64, software presentation, opt-in backend.** Ruvue 0.1.0-alpha.2 development sources with Ruvis development contract 1, including `native-style` and `frame-hook` revision 1. The Ruvis source must clip pending damage to the current surface after resize. The published geometry-only alpha does not satisfy these requirements.

Tested Ruvis revision [b8e6575](https://github.com/zz-ai-creator/Ruvis/commit/b8e6575dd7ae5d97e731ab293e72908c4165f4b0)

## Reproduction

Use an interactive desktop with PowerShell 7, Rust, Python 3 and psutil. Supply a sibling Ruvis checkout or set `RUVIS_PATH`. Keep the default build cache, install the V8 prerequisites and leave the windows unobstructed. Run from the Ruvue root without Python optimization.

```powershell
cargo build --locked -p ruvue-cli --no-default-features
python tools/accept-ruvis.py
```

The runner accepts individual stages `integration`, `replay`, `builds` and `measure` in that order. Local evidence under `target/m99` includes event outcomes, UI trees, PNGs, dependency lists and measurement samples. Each measurement row contains first presentation in ms, working set and private memory in MiB, and CPU percent relative to one core.

## Functional gates

- Layout, Settings, Recorder and Styles must pass 9, 9, 13 and 21 steps respectively on both QuickJS and V8. All 104 steps passed. They cover keyed rows, model round trips, timer cancellation, modal disposal, hidden state, control colors and bound dimensions.
- Nine native integration tests passed with QuickJS. The worker test batches 100 ordered events into one two-field patch. Blocking the script worker must still allow native frames and preserve newer edits. The editor test covers composition, commit and undo through synthetic input.
- Layout and Styles each produce eight trees and screenshots at widths 640 and 840, scales 1× and 2× and two themes. Require stable element identity and at most one logical pixel of scale-dependent rounding. Require distinct theme images. Continuous resize also checks damage bounds and exact pixel equality with a fresh scene at each size. The 1280 × 920 to 840 × 460 transition exposed an out-of-bounds write attempt. The corrected engine passed the sequence including a return to width 640.
- The Ruvis-only CLI and all five Release applications have no Slint dependency. The generated Rust sources pass a Slint reference check. Output directories carry the Ruvue notices and the selected Ruvis crate's LICENSE. The audit does not establish complete third-party redistribution compliance.

## Release sample

Five fresh processes per case, rotating launch order and retaining OS caches. Timing starts at Rust main and ends in the first presentation callback with mounted content. It excludes process creation and scanout. Sample memory 150 ms after the signal and CPU over the next 800 ms. Each probe includes the same delayed shutdown thread. Require every start below 1 s and every working set below 128 MiB. These are smoke thresholds. Build times are single CLI observations with shared dependencies. Sizes refer to uninstrumented executables.

Case | Median ms | Max ms | Median working MiB | Median private MiB | Median CPU % | Binary MiB | Build s
---|---:|---:|---:|---:|---:|---:|---:
Direct | 74.03 | 76.21 | 16.29 | 4.65 | 0.0 | — | —
Hello | 61.75 | 80.07 | 16.43 | 4.68 | 0.0 | 4.34 | 11.15
Layout | 105.34 | 116.55 | 22.03 | 8.48 | 0.0 | 5.68 | 14.86
Settings | 100.21 | 145.03 | 20.31 | 7.36 | 0.0 | 5.57 | 3.58
Recorder | 101.23 | 124.97 | 19.15 | 6.56 | 0.0 | 5.59 | 3.56
Styles | 102.06 | 140.09 | 19.81 | 7.12 | 0.0 | 5.58 | 3.94

Only Direct and Hello share the same content, root size, font settings and native engine. Direct constructs the scene with Rust. Hello uses generated Ruvue code. Other applications use QuickJS and different layouts. Small differences between five-sample medians cannot establish a stable overhead.

## Decision

Keep Ruvis opt-in. Before [M10](m10.md) promotion, verify OS IME candidate placement and screen readers, other platforms, sustained scroll and edit latency, frame interval tails under load, distribution notices and portable components. No uncapped FPS, GPU or platform parity claim follows from this run.
