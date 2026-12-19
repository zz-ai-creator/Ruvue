# 平台与实测

[English](platforms.md) · [文档](../README.zh-CN.md)

本报告的实测环境为 Windows 桌面。通过当前 CLI 的 `desktopRenderers` 查询软件和 GLES 选项。离线断言使用软件输出。纹理呈现需在匹配的 Windows ANGLE 宿主核验。此处未给出 macOS 或 Linux 桌面验收结论。

## 从保存到观察到变化

| Sample / 样例 | N | P50 ms | P95 ms | Max ms |
|---|---:|---:|---:|---:|
| Rust Counter | 30 | 216 | 239 | 246 |
| Rust Tags | 30 | 225 | 243 | 243 |
| TS + V8 run | 1000 | 294 | 1007 | 2283 |
| TS + QuickJS run | 1000 | 241 | 346 | 1105 |

前两行预热后修改模板文字和间距，包含监听与 UI 自动化轮询。后两行修改脚本并执行新动作，测量终点不同。V8 TS 宿主首百到末百样本的私有内存中位数由 17.38 增至 28.67 MiB，延迟长尾及内存增长仍待解决。

[M29](../m29-review.zh-CN.md) · [M27](../m27-delivery-review.zh-CN.md) · [Performance / 性能](../performance.zh-CN.md)
