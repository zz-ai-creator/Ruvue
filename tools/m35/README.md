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

## Viewport and clipping

Run `python tools/m35/clip.py target/debug/ruvue.exe` and optionally append the renderer checkout. The same 9 checks run in Rust and both JS and TS on each VM at 1×, 1.25× and 2×. The parent scrolls while the observed child retains its own size and scroll offset.

A div handler for `@viewport` accepts a prefix of `(x, y, maxX, maxY, width, height, visible, left, top, right, bottom)`. The first six numbers use logical units. The last four are the half-open client pixel edges of the clipped draw rectangle. Fully clipped nodes report false and zero edges. The rectangle does not account for opaque siblings or rounded corners. Subscriptions compare the last delivered sample per mounted node, so unchanged geometry does not wake unrelated handlers. Use Tasks::on_notify for background work.

在 div 上使用 `@viewport`，参数可按上述顺序取前若干项。前六项使用逻辑单位，末四项是客户区物理像素裁剪边界，右边和下边不包含在内。完全裁掉时可见标记为 false，四边为零。矩形不反映兄弟节点遮挡或圆角。每个挂载节点独立比较上次样本。后台通知请用 Tasks::on_notify。

## Explorer interaction probes

Run `ruvue test tools/m35/Carry.rv --scenario tools/m35/carry.json --engine native --ruvis-path ../Ruvis`. Substitute `Escape.rv` and `escape.json` for the keyboard test, or `Modifiers.rv` and `modifiers.json` for click modifiers.

- `@click="select(item.id, $event.shiftKey, $event.ctrlKey, $event.altKey, $event.metaKey)"` reads the activation edge in Rust. Explicit fields need activation-modifiers revision 1. Ordinary row arguments and `@contextmenu="context(item.id)"` stay independent. A reused slot must pass its current row ID.
- Register `@keydown.escape.prevent="escape"` on window to handle an unfocused scene. A focused descendant with its own preventing handler wins. The document-box fixture failed at step 2 before adf0818 and passed all 10 steps with both registry 0.2.2 and the local renderer. An embedded modal still has its own input scope.
- Carry updates its own button label between two moves. Replacing a claimed listener previously cancelled the drag at step 6. With 9a81f3d, the generated host passed 9 steps at 1×, 1.25× and 2×. Explorer confirmed the actual Windows 125% cross-pane copy with 1be4ecf, including confirmation, refresh, and matching file contents.
- Rust desktop `tasks.host().file_clipboard_with(app::FileClipboard::Read, move |reply| { /* enqueue and notify */ })` accepts one request per window, shared with text. Write takes a Vec<PathBuf>. Read returns Ok(Some(paths)), write returns Ok(None). Check enqueue failure and platform errors separately. Runs during visible desktop preparation. No system cut flag. Isolated host tests cover invalid Unicode and nested requests. Real clipboard interoperability is tracked separately.

窗口无焦点时将 Escape 兜底写在 window 上。行点击按事件发生时读取修饰键，拖动反馈保留同一节点的监听。文件路径以 Rust 原生类型传递，最多 4096 条，共 1 MiB。回调只做短操作，通过应用队列和通知交付结果。

## M6 window trace

Run `python tools/m35/segments.py ../RV-Explorer/target/m36/trace-fix` on the saved M6 run. The reader checks contiguous frame indices, one window, no input loss and 48 scroll frames per dataset. The 12-input groups follow the order in Explorer's trace-m6.py. The last interval has no next input and is excluded from the interval median. In both datasets all 48 scroll frames had no synchronization, followed by a sync in the very next frame. These are observations of ordering. A sync could also contain unrelated work.

| Entries | Short down / up | Long down / up |
|---|---:|---:|
| 10,000 | 13.950 / 21.539 | 3.330 / 4.701 |
| 100,000 | 11.897 / 10.469 | 3.143 / 3.132 |

These are median present times in ms for the scroll frame alone. The independent Release M3.1.1 notify fix1 vs M6 fix1 benchmark in Explorer docs/m36-review.md has 36 short samples per direction, 60 long. Short down P95 grew from 14.53 to 21.36 ms, short up median from 29.86 to 31.09 ms. The warmed startup to first visible row for 100,000 entries was 176.82 vs 186.44 ms. Working set was 65.93 vs 69.02 MiB and private commit 49.98 vs 51.62 MiB. This is a separate application with a 24-row pool. It does not measure cold OS startup or full enumeration.

### Isolated viewport timing trial

A separate local Release build used copied M6 sources, empty files named file000000.txt and up, Ruvis 9c9e576 and Ruvue 67dc7ef. The candidate added the pending early viewport observation and corrected the Cargo GPU feature spelling. Identical executable hashes exposed an initially stale Cargo build. Only the explicitly rebuilt pair was compared. The original trace script failed on an unavailable queuedLatency after 48 wheel frames. The copy retained null for unavailable metrics and kept every timing, input and assertion unchanged.

Across both 10k and 100k, each with 48 wheel frames, the first worker list delta or snapshot consistently appeared two frames after scrolling on the baseline, one frame after scrolling on the candidate. Both had zero syncs on the scroll frame and a sync on the next frame. The median interval between inputs dropped from four frames to three. Median scroll-frame present times were 6.260 to 6.349 ms for 10k and 6.094 to 6.115 ms for 100k. No claim of faster presentation or visual completeness follows from the earlier delta. A missing worker sample is reported as null.

## Rust pointer replay

Run `ruvue test tools/m35/RowDrag.rv --scenario tools/m35/row-drag.json --engine native --scale 1.25 --ruvis-path ../Ruvis --json`. Repeat with Point.rv and point.json, then Marks.rv and marks.json. Use Ruvis 17458c6 or a compatible checkout. Plain drag groups require pointer-group-drag 1. Point popovers require overlay-point 1. The preceding sibling remains the owner for focus and lifetime.

Use `@drag="move_row(item.id, $event.dx, $event.dy)"` for cumulative logical displacement. Use `$event.x` and `$event.y` in dragend, contextmenu or dblclick for logical client coordinates. Cancel receives no coordinates. Double click normally dispatches click, dblclick, click. Replay the actual nested checkbox hit area before attributing a selection change to bubbling.

## Native collection navigation

Run `ruvue test tools/m35/Navigation.rv --scenario tools/m35/navigation.json --engine native --scale 1 --json`. Repeat at 2x and with a local renderer providing list-navigation 1. The collection installs its own scroll area on an empty div. Leave CSS overflow unset. A style refresh on height recovery must preserve the native axes. The scenario starts at zero height, seeks by index and key, reverses 10,000 rows, checks the mounted key, then exercises the last index, an invalid index and a deleted key.
