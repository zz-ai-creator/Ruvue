# Drawing 视口接入计划

与 Rust-first 并行接入。Ruvis 锁定 208a6ae96d1891e59c77d37dfde36f86ae43c081，能力版本为 canvas2d 2、drawing 2、path-submission 1。以下为目标契约，锁定依赖本身不代表模板接入已验收。

- `<canvas>` 对应 Ruvis Canvas2D 的即时绘图。使用 Canvas2D::recording 和 sync，分别记录 Paths、Bitmap 提交及渲染器软件回退。
- 新增独立的 `<drawing :source="scene" />`（拟定语法）。首版用 Rust 脚本 API 创建和更新 Drawing，模板编译器验证专用来源类型并直接挂载原生视口。布局决定尺寸，拒绝标量和外部表面来源。声明式图形子标签留待后续评估。
- `<surface>` 继续支持 Window、Bitmap、Texture，保持原绑定和尺寸语义，不接入 Drawing。交付时提供三类标签的独立示例、绑定诊断和生命周期说明。
- Rust 工作线程只传类型化来源和版本，UI 线程持有视口。首个有效布局挂载，尺寸或 DPI 改变时更新，内容版本变更触发损伤重绘。换源、卸载或设备丢失时按代次解除旧订阅，拒绝迟到更新。隐藏期间暂停提交，恢复时按最新版本重绘。不得经中间位图展示。
- Drawing 独占无边框无内边距的双轴裁剪内层节点。写入布局后、渲染前调用 sync_viewport，用 viewport_point 和 hit 转换事件，销毁前 detach。
- Rust 组件验收覆盖动态换源、重排、条件卸载、窗口尺寸与倍率变化、CPU/GPU 资源释放和无中间位图证据。回归三类旧来源及模板和样式热编辑。
