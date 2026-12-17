# M10-8 performance baseline

[Desktop window and GPU acceptance report](m10-8c.md)

[简体中文](performance.zh-CN.md) · [Adoption criteria](m10.md)

## Scope

Use the [reference workload](../tools/performance/App.ruvue) or supply an equivalent component library entry. Install Python 3.10+ and psutil. Build the CLI with the Ruvis source available as documented in the [acceptance guide](m10-acceptance.md). Prebuild both entries with `tree --release` before a quiet measurement run. Run one host at a time. Keep builds, power policy, display scale and background load fixed.

```sh
cargo build --locked -p ruvue-cli
for engine in quickjs v8; do
  python tools/performance/measure.py --cli target/debug/ruvue --engine "$engine" --out "target/base-$engine.json"
  python tools/performance/measure.py --cli target/debug/ruvue --engine "$engine" --entry "$COMPONENT_ENTRY" --out "target/library-$engine.json"
done
```

The CLI builds an optimized software preview. Each run starts a separate process. The build command itself also opens a preview, so OS caches may already be warm. Record the binary hash and size, cache status and combined build/check/tree wall time separately. `launchMs` includes process creation and the first readiness notification. `readyMs` covers initialization through first software render. Remount includes teardown of the previous view.

## Workload and checks

At 800 × 600 and 1×, use a 32 px Search input and a 568 px scroll viewport with 100 keyed 32 px buttons. Exercise three remounts, one second of idle time, 166 scroll updates (2632 px down and back), 100 single-character appends and 100 alternating full-list label changes. The last button runs a 100 ms script loop. Submit a native wheel event immediately after enqueueing this action and paint before synchronizing the worker. Check the last row at y = 568 then 576, the changed label, a recovery edit and the complete input value. Reject missing damage or actions. The separate scroll sample measures enqueue-to-paint, without asserting precisely when the worker began execution.

Keep individual timings, repaint area in physical pixels, per-phase working set and private bytes when available. CPU percentages include automation and use 100% per logical core. Short phases can fall below the OS sampling resolution. Compare per-process medians and nearest-rank P95 across at least three launches. Use 16.67 ms per interactive update as a 60 Hz investigation threshold. Count overruns separately from dropped frames. Exclude startup, remount and deliberate stalls from this threshold.

## Comparison boundaries

Run the Ruvis `baseline` Release example for the direct Rust path. Its batch directly changes visuals and its deliberate stall sleeps on the main thread. The component library supplies the corresponding Fluent UI React production page. Browser automation includes driver and animation callbacks. Keep all three measurement paths separate. Preview edits and batch timings include synchronous settlement, scenario dispatch and software render. They cannot establish desktop input-to-present latency, GPU damage, real frame pacing or cold disk startup. Capture those independently before changing backend defaults.

## Paired validation

[Optimization plan](m10-8b.md)

Save the executable reported by each Release tree command before rebuilding. Use the same workload, theme, scale, features and engine for both revisions. Set BEFORE and AFTER to those copies, CLI to the current executable and COMPONENT_ENTRY to the library fixture. Repeat with V8 and with the base workload. Use separate output files. Paired runs alternate launch order, verify hashes before and after, and exclude tracing and deliberate worker observation.

```sh
python tools/performance/measure.py --baseline "$BEFORE" --candidate "$AFTER" --engine quickjs --workload fluent --runs 5 --out target/pair.json
python tools/performance/measure.py --candidate "$AFTER" --engine quickjs --workload fluent --trace --out target/profile.json
python tools/performance/measure.py --candidate "$AFTER" --engine quickjs --workload fluent --stall-probe --out target/stall.json
python tools/performance/check_sync.py "$AFTER" tools/performance/interaction.json
python tools/performance/fixture.py --entry "$COMPONENT_ENTRY" --rows 1000 --changed 10 --out target/scale/App.ruvue
python tools/performance/measure.py --cli "$CLI" --engine quickjs --entry target/scale/App.ruvue --rows 1000 --changed 10 --trace --out target/scale/trace.json
```

- In measurement mode, `RUVUE_TRACE=1` enables per-step counters. Each flush accumulates bridge, synchronization and render time. Planning and style selection, comparison and construction are inside synchronization. Layout and paint include text layout and text paint respectively. Worker queue, execution, transfer and delivery may overlap UI phases. Do not add these columns. Initial worker mount is excluded. Remount includes teardown and creation.
- Evaluated and reused count component projections, including non-list fields. Payload bytes count in-memory entries and UTF-8 content, excluding container capacity. Unchanged blind writes are filtered at the worker mirror. A changed list still crosses as a complete value. Preserve revision checks and ordered input events.
- The stall probe submits the click, waits up to two seconds for handler execution, then times the wheel and paint. It requires worker activity before and after paint, native damage, correct final geometry and a successful recovery edit. The ordinary blocked sample preserves enqueue-before-paint timing.
- The synchronization check runs deterministic scenarios twice per theme and scale with forced planning and normal invalidation. Compare the frame hash, elements and event history after every action in the same binary. This diagnoses skipped work independently of the renderer's own full-redraw tests.
- Vary rows between 100 and 1,000 and changed rows between 1, 10 and 100. Use the generated fixture for each matching run. Only the original 100-row library workload with all rows changed is subject to the interactive budget. Peak memory fields are null on unsupported platforms.
