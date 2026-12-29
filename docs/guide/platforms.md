# Platforms and measurements

[简体中文](platforms.zh-CN.md) · [Docs](../README.md)

This report covers Windows desktop. Check `desktopRenderers` in `ruvue capabilities --json` for the matching CLI. Use `software` (the default) for offline assertions. On Windows, `gpu` requires `ruvis/gpu`. Ruvis manages the graphics device and driver interface. Its current Windows implementation uses Vulkan. Confirm hardware acceleration on the target machine.

## Save to observed update

| Sample / 样例 | N | P50 ms | P95 ms | Max ms |
|---|---:|---:|---:|---:|
| Rust Counter | 30 | 216 | 239 | 246 |
| Rust Tags | 30 | 225 | 243 | 243 |
| TS + V8 run | 1000 | 294 | 1007 | 2283 |
| TS + QuickJS run | 1000 | 241 | 346 | 1105 |

The first two rows change text and spacing after warm-up, including watcher and UI Automation polling. The last two change scripts and invoke the new action. These workloads have different endpoints. V8 TS host private memory medians rose from 17.38 to 28.67 MiB between the first and last hundred samples. Tail latency and memory growth remain open.

[Performance / 性能](../performance.md)
