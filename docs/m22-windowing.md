# M22.13–M22.18 · Windowing native Rust components

> **Deferred.** M22.13–18 are paused. The original scope and gates below are preserved. [M23.0 Rust by default with optional TS/JS](rust-first.md) comes first.

[Full design and measurements in Chinese](m22-windowing.zh-CN.md) · [Implementation checklist](superpowers/plans/2026-12-19-rust-windowing.md) · [M22.12 review](m22-scaling-review.zh-CN.md) · [Roadmap](rust-first.md)

**Proposed work only.** The baseline is [Ruvue 58074df](https://github.com/zz-ai-creator/Ruvue/commit/58074df0eacb2ead73bee43f8960fa4e42b8fd32) with [Ruvis 3f582b9](https://github.com/zz-ai-creator/Ruvis/commit/3f582b91e00de8793a48dd4ff1ea2ff0d31938e1). Windowing currently runs only in a test copy of a prepared host. M23 retains responsibility for composition and cross-package components. Rufluent integration remains paused.

Keep the ordinary Rust `Vec`, keyed `v-for`, worker, tasks and component generations. Separate the lifetime of a mounted scene row from that of a Rust instance. At 10,000 rows the earlier experiment retained all 10,000 instances and mounted 10–11 rows. Private memory fell from 99.82 to 44.23 MiB after the first frame. This does not make total memory independent of list length.

| Stage | Deliverable and decision |
| --- | --- |
| M22.13 | Freeze the reference for focus, Tab order, capture, delayed input, key reuse, tasks, editing, IME and accessibility. Test clipping separately from deletion. Compare identical inputs and numeric offsets without compensating scrolls |
| M22.14 | Measure real software and ANGLE windows. Split host callbacks, rendering, final submission and buffer exchange. Run hardware pixel readback separately. Freeze budgets and **pause for review** |
| M22.15 | Route eligible fixed-height text through the normal native development and Cargo hosts behind an internal switch. Validate before mutation, preserve numeric offsets, invalidate stale handles and keep ordinary fallback available |
| M22.16 | Test one button and a timer per row. Compare input order, accessibility, task completion and lifetime across scrolling and deletion. Editors, variable heights, nested loops and cross-row references keep all scene rows. **Pause for review** |
| M22.17 | If eligible, test a proposed explicit `v-window` marker on the scrolling parent. Derive row height from CSS. Validate document compatibility, capability discovery, hot reload, failure recovery and an application-wide opt-out |
| M22.18 | Compare the frozen release, the candidate with windowing disabled and the opt-in path. Decide separately for static and interactive rows. **Stop for review before M23** |

## Real-window evidence

For each of 55 recorded Release ANGLE scroll frames per path, subtract layout and paint from the host's presentation interval. The median remainder rose from 1.875 to 6.609 ms while median collection fell from 4.816 to 0.010 ms. Presentation P95 was 7.439 versus 7.453 ms. These observations do not identify the blocking call. Measure normal swaps and partial posts where available. Separate CPU wall time, hardware submission, and time to return from presentation. Record the adapter, driver, refresh rate, retries and software fallback. Never count diagnostic readback, startup, or extra synchronization as steady-state scrolling.

## Proposed release gates

Use at least five alternating pairs of independent processes per primary configuration. Compare identical loads. Keep exact RGB checks within each renderer and separate cross-renderer differences. Missing hardware coverage remains unverified. Preserve every failure and the original QuickJS and visual records.

For 10,000 static rows target reductions of at least 40% in first-frame P50, 75% in software offscreen small-scroll P95, 50% in software window presentation P95, 35% in private memory and 25% in peak commit. For button rows require 25% lower software window P95 and 20% less private memory. Only claim an ANGLE improvement with at least 10% and 0.5 ms lower presentation P95 and improvement in four of five pairs. A repeatable slowdown exceeding both 5% and 0.5 ms blocks the affected rollout. Unchanged ANGLE presentation can coexist with lower CPU work and memory.

Plain lists stay unchanged. Template and CSS edits must cause zero Rust compilation and linking on a matching warm host. A changed Rust function body is the positive control. No public marker, flag or runtime behavior described here has shipped.
