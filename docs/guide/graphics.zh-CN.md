# 原生绘图

[English](graphics.md) · [文档](../README.zh-CN.md)

运行[图形样例](../../apps/cli/tests/fixtures/rust/graphics/App.rv)切换来源、平移、缩放、隐藏及重新挂载。两类视口都需要 CSS 尺寸。

```vue
<drawing class="box" :source="alternate ? second : first" aria-label="Artwork" @dblclick="pick"/>
<canvas class="box" :source="alternate ? blue : red"/>
```

- `canvas` 使用 Rust 的 `CanvasSource` 记录即时绘图命令，来源变化时更新绘制。
- `drawing` 用 `DrawingSource` 保存几何对象，相机和命中测试共用坐标系统。形状由 Rust API 创建。
- `surface` 显示外部生产的帧。参见[生产者示例](../../examples/surface)和[纹理条件](../m19-texture.zh-CN.md)。离线纹理树只能验证几何，实际像素需在目标 GPU 宿主验证。
