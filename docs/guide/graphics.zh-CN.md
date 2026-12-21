# 原生绘图

[English](graphics.md) · [文档](../README.zh-CN.md)

运行[图形样例](../../apps/cli/tests/fixtures/rust/graphics/App.rv)切换来源、平移、缩放、隐藏及重新挂载。两类视口都需要 CSS 尺寸。

```vue
<drawing class="box" :source="alternate ? second : first" aria-label="Artwork" id="poster" @dblclick="pick($event.clientX,$event.clientY)"/>
<canvas class="box" :source="alternate ? blue : red"/>
```

- `canvas` 使用 Rust 的 `CanvasSource` 记录即时绘图命令，来源变化时更新绘制。
- `drawing` 用 `DrawingSource` 保存几何对象，相机和命中测试共用坐标系统。形状由 Rust API 创建。
- `surface` 显示外部生产的帧。参见[生产者示例](../../examples/surface)和[纹理条件](../m19-texture.zh-CN.md)。离线纹理树只能验证几何，实际像素需在目标 GPU 宿主验证。

## 创建图形并测试命中

双击只传递客户区坐标。应用通过元素实例请求拾取，在下一帧按票据读取世界坐标与图形 ID。需使用支持标准事件和 node-parent 1 的 Ruvis 候选。

```sh
ruvue run apps/cli/tests/fixtures/rust/graphics/App.rv --watch --ruvis-path ../Ruvis/target/parent
```

```vue
<script lang="rust">
use ruvue_runtime::graphics::{CanvasSource, DrawingSource, Path};
struct State {
    picked: String,
    first: DrawingSource,
    second: DrawingSource,
    red: CanvasSource,
    blue: CanvasSource,
    mounted: bool,
    visible: bool,
    alternate: bool,
}
fn init() -> State {
    let red = Path::rect([8., 8., 24., 24.], 0xd13042).unwrap();
    let blue = Path::rect([8., 8., 24., 24.], 0x1278cb).unwrap();
    let mut first = DrawingSource::default();
    let mut second = DrawingSource::default();
    first.set(1, red.clone());
    second.set(u64::MAX, blue.clone());
    State {
        first, second, picked: "none".into(), red: CanvasSource::new([red]), blue: CanvasSource::new([blue]),
        mounted: true, visible: true, alternate: false,
    }
}
impl State {
    fn pick(&mut self, x: f64, y: f64, tasks: &mut Tasks<Self>) {
        let host = tasks.host().clone();
        if let Some(ticket) = host.document().get_element_by_id("poster").and_then(|el| el.pick([x as f32, y as f32])) {
            tasks.after_frame("pick", move |state| {
                if let Some(app::Reply::Pick(hit)) = host.take_result(ticket)
                    && let Some(id) = hit.shape
                {
                    state.select_shape(id, hit.point[0].into(), hit.point[1].into());
                }
            }).unwrap();
        }
    }
    fn select_shape(&mut self, id: String, x: f64, y: f64) {
        self.picked = format!("{id} at {x:.1},{y:.1}");
    }
    fn swap(&mut self) { self.alternate = !self.alternate; }
    fn hide(&mut self) { self.visible = !self.visible; }
    fn toggle(&mut self) { self.mounted = !self.mounted; }
    fn zoom(&mut self) { self.second.camera([40., 0.], 2.); }
    fn pan(&mut self) { self.second.camera([40., 0.], 1.); }
}
</script>
```

1. 双击上方绘图区红色方块内部，结果包含图形 ID 1 和局部坐标。下方画布重放记录的路径。
2. 先按 Swap 切到蓝色，再按 Pan 或 Zoom。两个动作都更新第二个相机。双击移动后的图形，核对 ID 不变。保留字符串 ID，避免丢失 64 位精度。
3. 两次 Hide 验证隐藏恢复，两次 Mount 移除并重建视图。父级仍持有两个来源，不再使用时释放所有者。
4. 外部帧参阅[生产者](../../examples/surface/preview.rs)和[绑定](../../examples/surface/App.rv)。调整大小后对比生产尺寸与 `ResizeObserver`。单独核验像素和设备回退后再判断 GPU 绘制。
