# 平台与实测

[English](platforms.md) · [文档](../README.zh-CN.md)

本报告的实测环境为 Windows 桌面。通过当前 CLI 的 `ruvue capabilities --json` 查询 `desktopRenderers`。离线断言使用默认的 `software`。当前快照支持 `skia-gpu`，但缺少逐帧硬件加速证明。请使用默认的 `software`。严格 GPU 请求会报错。

## 从保存到观察到变化

| Sample / 样例 | N | P50 ms | P95 ms | Max ms |
|---|---:|---:|---:|---:|
| Rust Counter | 30 | 216 | 239 | 246 |
| Rust Tags | 30 | 225 | 243 | 243 |

前两行预热后修改模板文字和间距，包含监听与 UI 自动化轮询。后两行修改脚本并执行新动作，测量终点不同。

[Performance / 性能](../performance.zh-CN.md)
