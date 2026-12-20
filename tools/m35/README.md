# M35 acceptance

Run from the Ruvue root. Use a checkout of RV-Explorer with the original M3.1.1 evidence extracted. Neither reader starts a desktop process.

~~~sh
python tools/m35/baseline.py ../RV-Explorer
python tools/m35/replay.py ../RV-Explorer/target/m31/replay-20261220-084144/samples.jsonl
python -m unittest discover -s tools/m35
~~~

The first command verifies both executable hashes against versions.json and validates the completed 54 + 8 + 10 trials. It reports linearly interpolated percentiles across individual inputs. The second command requires an explicit replay, excludes calibration and rejects failed trials. See the application repository's docs/m35-handoff.md for capture conditions. Its three interrupted M2.2 runs remain failures outside the completed population.

Windows Release, primary display 125%, 1525×950 physical client area. Each row below compares M2.2 to M3.1.1 in milliseconds. The endpoint is the first matching row. The separate replay used a different session.

| Input | Samples per build | Old P50 / P95 | New P50 / P95 |
| --- | ---: | ---: | ---: |
| 96 forward | 312 | 77.765 / 130.253 | 11.95 / 14.899 |
| 6 both directions | 88 | 6.385 / 9.3615 | 7.23 / 14.0545 |
| Replay +6 | 48 | 4.76 / 7.6365 | 5.13 / 7.116 |
| Replay −6 | 40 | 4.835 / 8.745 | 11.055 / 14.918 |

The reverse regression stays open. Five returns to the parent took a median 69.70 ms with maximum 81.96 ms on replay. The original 115.42 ms outlier remains recorded. M3.1.1 idle CPU over four one-second samples peaked at 1.6% of one core. No cold OS-cache claim, worker completion timestamp or per-stage attribution follows from these samples.

## Pointer routing

~~~sh
python tools/m35/pointer.py target/debug/ruvue.exe ../Ruvis
~~~

Requires pointer-group-gestures revision 1 for div. The tests feed logical client coordinates to the native input router at 1×, 1.25× and 2×. At fractional DPI, the callback receives the sampled physical pixel converted back to logical units. The contextMenu test injects the native gesture after hit testing. It does not test the operating system input driver.
