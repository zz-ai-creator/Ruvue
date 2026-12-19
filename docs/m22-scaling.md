# M22.7–M22.12 · Scaling native Rust lists

[Full proposal and measurements in Chinese](m22-scaling.zh-CN.md) · [Implementation checklist](superpowers/plans/2026-12-19-rust-list-scaling.md) · [Roadmap](rust-first.md) · [M22.6 review](m22-final-review.zh-CN.md)

**Paused after M22.12.** The [windowing review](m22-scaling-review.zh-CN.md) covers 10,000 native Rust row instances, private memory, software presentation and ANGLE. Ordinary lists still mount every row. See the [layout and viewport review](m22-viewport-review.zh-CN.md) for the 1,000 and 10,000 row measurements and the [reorder review](m22-reorder-review.zh-CN.md) for the M22.8 baseline.

Compare against [Ruvue d233443](https://github.com/zz-ai-creator/Ruvue/commit/d2334439f7379bbe653203006180bed29a5a273f) and [Ruvis 8375f75](https://github.com/zz-ai-creator/Ruvis/commit/8375f756742f397fa04bec557da6911bd3806543). Keep M23 for composition and cross-package support.

The current [Rust task list](../examples/rust-tasks/App.rv) renders row numbers. Reversing 1,000 rows changes their text even when identities survive. Three additional runs of the existing native development host measured median text layout time of 817 ms within 985 ms of layout per reversal. During draft typing the same counters were 0.016 ms and 16.058 ms. Investigate these workloads separately. Measurement callbacks can hit a cache.

| Stage | Deliverable and decision |
| --- | --- |
| M22.7 | Separate genuine mounts, moves, leaf measurements, cache hits, display list collection and painting. Compare numbered and unnumbered rows. |
| M22.8 | Apply one validated permutation per changed parent. Preserve live handles, editing history and tasks on compatible moves. Review before adding caches. |
| M22.9 | Identify repeated work after reordering. Reuse existing Taffy and text caches first. Bound any additional storage and verify invalidation against an uncached run. |
| M22.10 | Skip descendants only when the complete subtree is provably clipped. Verify damage, scrolling, input and accessibility. Review again. |
| M22.11 | If offscreen nodes still dominate at 10,000 rows, test explicit windowing on fixed-height display rows. Keep ordinary `v-for` semantics unchanged. |
| M22.12 | Compare individual optimizations, document regressions and decide which paths to enable. Pause before M23. |

Proposed goals against a paired M22.6 incremental baseline are a 50% reduction in median reversal time and 25% reductions in both P50 and P95 for toggling and typing at 1,000 rows. Freeze thresholds after measuring variability. Preserve native Rust execution without a VM, deterministic editor and task behavior, exact frame comparisons, and zero warm Rust compilation and linking for template and CSS edits. Keep Rufluent integration paused.
