# Platforms and measurements

[简体中文](platforms.zh-CN.md) · [Docs](../README.md)

Windows desktop is the tested environment for this report. Check `desktopRenderers` in the matching CLI for software and GLES options. Use software output for deterministic offline assertions. Verify texture presentation on a matching Windows ANGLE host. No macOS or Linux desktop result is claimed here.

## Save to observed update

| Sample / 样例 | N | P50 ms | P95 ms | Max ms |
|---|---:|---:|---:|---:|
| Rust Counter | 30 | 216 | 239 | 246 |
| Rust Tags | 30 | 225 | 243 | 243 |
| TS + V8 run | 1000 | 294 | 1007 | 2283 |
| TS + QuickJS run | 1000 | 241 | 346 | 1105 |

The first two rows change text and spacing after warm-up, including watcher and UI Automation polling. The last two change scripts and invoke the new action. These workloads have different endpoints. V8 TS host private memory medians rose from 17.38 to 28.67 MiB between the first and last hundred samples. Tail latency and memory growth remain open.

[M29](../m29-review.zh-CN.md) · [M27](../m27-delivery-review.zh-CN.md) · [Performance / 性能](../performance.md)
