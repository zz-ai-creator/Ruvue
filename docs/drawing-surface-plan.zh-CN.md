# Drawing 视口接入计划

## 协议 28 已接入的 Rust 子集

在 Rust 的 State 里声明 `CanvasSource` 或 `DrawingSource`，从 `ruvue_runtime::graphics` 导入，使用门面包时也可从 `ruvue::graphics` 导入。模板使用同类型字段或同类型条件表达式。

```html
<drawing class="world" :source="alternate ? second : first"/>
<canvas class="meter" :source="meter"/>
```

用 CSS 指定宽高。宿主将绘图放入内容区的专用节点，外层保留边框与内边距。路径使用逻辑坐标和 0xRRGGBB 不透明颜色。首版支持非零环绕闭合多边形和矩形。

```rust
let bar = Path::rect([8., 8., 24., 24.], 0x158274).unwrap();
let mut first = DrawingSource::default();
first.set(1, bar.clone());
let meter = CanvasSource::new([bar]);
```

更新即时画面时替换整个 CanvasSource。保留式绘图使用 set、remove、edit 和 camera，批量更新请用 edit。相机变化共享几何数据，几何编辑使用写时复制，UI 线程逐项比较新旧集合并只更新变化的图形。大集合的编辑仍可能复制索引，时间轴仅提交当前片段的 128 个采样条。

每个视图独立维护弱引用目录。组件持有不可变版本，普通补丁只传版本键，UI 线程读取共享路径。相机和 Ruvis 节点仅存在于 UI 线程。卸载和开发视图替换前解除 Drawing 的瓦片关联。隐藏后重新显示时同步最新版本。组件库示例见 [Timeline.rv](../examples/rust-workbench/kit/src/Timeline.rv)。

验证时运行 `python tools/check-rust-graphics.py CLI 新目录`。切换来源、平移、隐藏后换源、恢复、条件卸载重建、模板和 CSS 热编辑在 1× 和 2× 下对照 96 个完整裁区。检查实际 rustc 调用和宿主哈希及修改时间。另用 `python tools/check-rust-workbench.py CLI 新目录 --timeline` 检查跨语言消费和提交类型。设置 `RUVUE_GRAPHICS_TRACE=1` 可从宿主标准错误读取 Paths 与 Bitmap 提交计数。直接路径提交不证明 GPU 后端无回退。

Rust 视口使用 `<drawing id="poster" :source="world" aria-label="Artwork" @dblclick="pick($event.clientX,$event.clientY)"/>`。第二次 click 后派发 dblclick。业务使用 app::Action::Pick 请求世界坐标与图形 ID，下一帧读取，未命中时 shape 为 None。保留十进制字符串以完整传递 u64。详见[图形指南](guide/graphics.zh-CN.md)。

尚未覆盖完整 Canvas2D API、单击命中、设备丢失和实窗 GPU 性能。现有 surface 来源单独维护。

## 原定范围

与 Rust-first 并行接入。Ruvis 锁定 208a6ae96d1891e59c77d37dfde36f86ae43c081，能力版本为 canvas2d 2、drawing 2、path-submission 1。以下为目标契约，锁定依赖本身不代表模板接入已验收。

- `<canvas>` 对应 Ruvis Canvas2D 的即时绘图。使用 Canvas2D::recording 和 sync，分别记录 Paths、Bitmap 提交及渲染器软件回退。
- 新增独立的 `<drawing :source="scene" />`（拟定语法）。首版用 Rust 脚本 API 创建和更新 Drawing，模板编译器验证专用来源类型并直接挂载原生视口。布局决定尺寸，拒绝标量和外部表面来源。声明式图形子标签留待后续评估。
- `<surface>` 继续支持 Window、Bitmap、Texture，保持原绑定和尺寸语义，不接入 Drawing。交付时提供三类标签的独立示例、绑定诊断和生命周期说明。
- Rust 工作线程只传类型化来源和版本，UI 线程持有视口。首个有效布局挂载，尺寸或 DPI 改变时更新，内容版本变更触发损伤重绘。换源、卸载或设备丢失时按代次解除旧订阅，拒绝迟到更新。隐藏期间暂停提交，恢复时按最新版本重绘。不得经中间位图展示。
- Drawing 独占无边框无内边距的双轴裁剪内层节点。写入布局后、渲染前调用 sync_viewport，用 viewport_point 和 hit 转换事件，销毁前 detach。
- Rust 组件验收覆盖动态换源、重排、条件卸载、窗口尺寸与倍率变化、CPU/GPU 资源释放和无中间位图证据。回归三类旧来源及模板和样式热编辑。

## 外部 surface 兼容复验

Ruvis 208a6ae，Windows。运行 `cargo test --locked -p ruvue-cli --test ruvis -- surface_ texture_ --include-ignored --test-threads=1`，5 项通过。覆盖 Window 布局和祖先合成拒绝、Bitmap 诊断及换源、Texture 显式选择和离线截图拒绝。运行 `python tools/texture-contract.py <Ruvis 路径>`，协议生产端接受 1007 项，复制 1001 项，替代 3 项，退役 3 项，结束时 pending 为零。

设置 `RUVUE_ANGLE_DIR` 后运行 `python tools/check-external-window.py <CLI> <新输出目录>`。使用已有脚本示例，QuickJS 和 V8 均记录 Window 挂载及一次卸载，两个 D3D11 纹理生产者均收到首代 Copied 回执。初次隐藏窗口运行时，两次 Texture 进程退出码为 0 但没有交付记录。工具使用可见实窗，要求收到交付回执后再向自己的窗口发送关闭消息。未验证纹理逐像素颜色、设备丢失或纯 Rust 组件直接绑定外部来源。
