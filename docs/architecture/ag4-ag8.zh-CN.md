# AG4–AG8 集成契约与迁移

[冻结基线](ag0-ag3.zh-CN.md) · [职责划分](ownership.zh-CN.md) · [并行开发与合入顺序](integration.zh-CN.md)

## 适用范围

本地 main 已纳入 AG0–AG3 的 55b5178。隔离候选 codex/ag4-ag8 合入 CSS 27e963d（含事件）和 Web a6cb62d。原始合并点是 30eb3fd。验收选用未修改的 Ruvis 141f46d。注册表 0.2.3 用于验证发布基线。应用 Web API 功能仍冻结，工具链源码迁移见下表。本轮没有发布新版本。

## 改动从哪里开始

| 目标 | 唯一维护入口 | 合入时要检查的消费者 |
|---|---|---|
| AG4 视图协议 | [ruvue-view 二进制模块](../../crates/ruvue-view/src/binary.rs) 定义 RVUI v6、开发 IR 32 和前缀检查。完整归档由 Archive 校验 | 编译产物、原生加载、热更新、CLI prepare、缓存键。旧 RVUI 和旧 IR 一律重建。Ruvis 契约仍为 1 |
| AG4 身份与事件 | [Live 和 Mounted](../../crates/ruvue-backend-ruvis/src/emit/runtime.inc) 持有实例、索引、父链和布局投影。模板映射后清空位置缓存 | Web 查询、集合和路由共用源元素祖先。匿名文本和生成盒不计入元素。伪元素动画保留自身来源，指针命中归属源元素。物理窗口仍接收窗口键盘捕获 |
| AG5 能力与装配 | [build 的 Renderer](../../crates/ruvue-build/src/renderer.rs) 解析选定路径、版本与能力。[后端 RendererFeatures](../../crates/ruvue-backend-ruvis/src/renderer.rs) 按同一份结果生成宿主 | Cargo 的重新构建输入、CLI 检查、静态与动态生成、缓存指纹。切换能力后重新启动开发宿主。禁止在 CLI 和 build 中各自追加注入点 |
| AG6 CSS | [ruvue-css](../../crates/ruvue-css/src/lib.rs) 拥有规则、值、条件、字体文法、颜色、关键帧与字节偏移。[sheets](../../crates/ruvue-compiler/src/sheets.rs) 解析路径，决定恢复策略 | compiler 和 backend 直接依赖同一组类型。关键帧使用定义处的来源和策略。嵌套导入严格检查。节点匹配、级联和 Ruvis 赋值由后端负责 |
| AG7 元素与模板 | [compiler 的 elements](../../crates/ruvue-compiler/src/elements.rs) 持有标签、分类与别名。组件身份在声明模块确定。[后端 elements](../../crates/ruvue-backend-ruvis/src/elements.rs) 持有降级后的控件事实 | 默认和具名组件导入优先，控件预处理、校验和发射使用同一身份。组件根的 title 保留为元数据 |
| AG8 元数据 | [CLI 组装入口](../../apps/cli/src/capabilities.rs) 汇合元素、事件、CSS 与 Web 四个领域。事件字段直接取自 view，输入能力组取自 build | [生成器](../../tools/docs.py) 校验能力、生成声明、Rust 与 TS 成员探针和文档。统一运行 [Web 门禁](../../tools/web-seal.py)，不另写一份能力表 |

## 工具链源码迁移

| 旧用法 | 当前用法 |
|---|---|
| ruvue_compiler 根下的 TAGS、layout_tag、popover_box、intrinsic_count、metadata_attribute | ruvue_compiler::elements 下同名项 |
| ruvue_compiler 根下的 Measure、Declaration、StyleRule、Keyframes 等 CSS 类型和纯规则 | 直接依赖 ruvue-css，使用 ruvue_css 根下同名项 |
| parse_stylesheet、stylesheet_cache_stats、StylesheetCacheStats | ruvue_css::parse、cache_stats、CacheStats。解析错误为 ruvue_css::Error，由编译器补充文件上下文 |
| 构建端分别探测 renderer_features 和 renderer_host | 用 ruvue_build::Renderer::resolve 选定能力，降低和装配消费同一份 features |
| v5 归档或 IR 31 | 用匹配的 CLI 执行 ruvue prepare，重新生成宿主和视图，开发宿主重新启动 |

这些变更会中断直接依赖旧工具链路径的 Rust 源码。无需为应用层增加 VM 或兼容逻辑。正式发布前需单独确定发行版本，并让相关包与锁文件同时升级。跨版本混用不在支持范围内。

## 验收与协作

- 每个领域修改自己的规则并补回归用例。共享协议由对应维护者一次提交生产者、消费者与失效测试。不同会话避免同时改根文件、能力组和生成索引。
- 在同一提交执行工作区测试、严格 Clippy、独立 V8、匹配 CLI 的文档检查和离线打包演练。核心门禁只覆盖无桌面路径。
- 完整 CSS 门禁使用固定的 RUVIS_PATH、浏览器和 TypeScript，包含 Web 门禁、实际宿主、热更新和浏览器样本。另跑被忽略的 CLI 宿主测试。记录实际通过、失败和未运行部分。
- [三引擎场景](../../tools/host-api.py) 覆盖 details 匿名盒、伪元素、隐式文本、窗口捕获与指针命中。[组件测试](../../crates/ruvue-backend-ruvis/tests/contracts.rs) 和 [CLI 严格检查](../../apps/cli/tests/tag_contracts.rs) 覆盖同名组件与外部样式。截断任一门禁，均不得将该门禁记为通过。
