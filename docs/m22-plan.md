# M22 · Reliable updates and incremental execution for Rust components

> **Deferred.** M22.13–18 are paused. The original scope and gates below are preserved. [M23.0 Rust by default with optional TS/JS](rust-first.md) comes first.

[Full plan and measurements in Chinese](m22-plan.zh-CN.md) · [Architecture](rust-first.md) · [Native templates](native-views.md)

Stages 22.0–22.2 were pushed in [b316392](https://github.com/zz-ai-creator/Ruvue/commit/b316392665b5224fc50fc52077c223d16a11ce50) with the [first review](m22-review.zh-CN.md). Stages 22.3–22.4 and the [incremental update review](m22-incremental-review.zh-CN.md) were pushed in [75eb874](https://github.com/zz-ai-creator/Ruvue/commit/75eb874e8ffc128ef1bcfe22aa5b55120e991ffc). Stages 22.5–22.6 and the [final architecture and performance review](m22-final-review.zh-CN.md) were pushed in [d233443](https://github.com/zz-ai-creator/Ruvue/commit/d2334439f7379bbe653203006180bed29a5a273f).

The [list scaling plan](m22-scaling.md) is paused after M22.12 at [58074df](https://github.com/zz-ai-creator/Ruvue/commit/58074df0eacb2ead73bee43f8960fa4e42b8fd32). See the [windowing and performance review](m22-scaling-review.zh-CN.md), [layout and viewport review](m22-viewport-review.zh-CN.md) and [M22.8 reorder review](m22-reorder-review.zh-CN.md).

The [M22.13–M22.18 proposal](m22-windowing.md) starts with interaction semantics and GPU window measurements. Implementation has not started. The original plan for M22.0–M22.6 follows.

Use the Rust component graph at `d18f4ea` with Ruvis `9556ea4` as the baseline. Keep ordinary Rust state, methods and vectors. All template evaluations must run on the native host with no JS VM. Maintain the independent view document and the warm-host checks for zero Rust compilation and linking on template and CSS edits.

| Stage | Deliverable and acceptance |
| --- | --- |
| 22.0 | Record native input traces, instance work, getter reads, row evaluation, encoding costs and UI planning. Reproduce the uppercase editor losing undo and moving its caret. Measure a single change and unrelated typing at 1, 10, 50 and 100 tasks. |
| 22.1 | Distinguish mount generations, view versions and edit revisions. Preserve identity across reorder and hiding. Reject stale work after deletion or same-key replacement. Keep the last usable view on failed replacement. |
| 22.2 | Correct accepted, rewritten and rejected input in place. Verify history, selection, composition, authoritative values, focus and ordered update requests even for repeated rejection. Support direct model bindings and explicit parent ownership. |
| 22.3 | Invalidate affected components. Check observable equivalence with full evaluation and no extra calls on independent instances. |
| 22.4 | Publish keyed list deltas and narrow UI planning. Verify that local edits avoid whole-list payloads and unrelated planning work. |
| 22.5 | Bind tasks and timers to instance lifetimes. Test cancellation, ordering, late results and virtual time. |
| 22.6 | Review correctness, resource use and measured costs before considering finer field-level tracking. |

**Stop after 22.2 for an architecture review.** The first three stages prioritize identity and input correctness. Keep the current full evaluator as a reference. At 100 tasks the baseline sends approximately 9 KB for a single toggle and plans 611 nodes while typing an unrelated draft. Treat these as measurements, not absolute timing budgets.

Cross-package components, a public lifecycle API and mixed Rust and JS/TS component graphs belong to later milestones. Keep the current compatibility tests and engine budgets. Keep Rufluent integration on hold.
