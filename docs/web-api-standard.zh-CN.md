# Ruvue Web API 标准化规范

本文规定新接口的设计和验收门槛。已交付范围以同版本 `ruvue capabilities --json` 的 `scriptHost`、[挂载 API](script-api.zh-CN.md) 和[事件规范](events-standard.zh-CN.md) 为准。目标接口未通过验收时不得写入可用列表。

## 标准和分层

- [DOM](https://dom.spec.whatwg.org/) 定义节点身份、查询、监听和派发。[HTML](https://html.spec.whatwg.org/) 定义元素行为、焦点、编辑控件和激活。[Selectors](https://www.w3.org/TR/selectors-4/) 定义匹配。[CSSOM View](https://drafts.csswg.org/cssom-view/) 和 [Geometry Interfaces](https://drafts.fxtf.org/geometry/) 定义坐标、滚动和矩形。Vue 负责模板语法、响应式更新与组件生命周期。
- Ruvue 实现逻辑树、默认行为、路由和宿主适配。Ruvis 保持现有自由接口。窗口、显示器、GPU、Drawing、Surface、虚拟网格、诊断和 Tasks 留在原生扩展。
- 纯 Rust 路径不启动 VM。Rust 采用 snake_case、具名结构体、枚举、Option 和 Result。JS、可擦除 TS 绑定同一 Rust 算法，共用执行路径。语言转换必须记录数值范围、缺失值和错误映射。禁止为某个脚本引擎单独实现选择器或传播算法。

## 兼容等级与发布

| 等级 | 发布条件 |
|---|---|
| standard | 公开范围内的返回值、身份、异常、时序、默认行为及生命周期已通过标准对照测试 |
| partial | 列出支持子集、错误和差异，未支持输入有可识别诊断 |
| experimental | 明示实验入口、限制及可变更范围 |
| native | 独立命名空间内的宿主能力，注明线程、快照及队列语义 |
| unsupported | 不导出可调用占位符，不把未实现伪装成空结果或成功 |

能力清单按接口和语言记录可用性。CLI 定义是发布清单来源，文档和声明由工具生成并校验。每次变更同步 Rust 实现、绑定、声明模板、示例、正反例和生成物。仅有同步路由内核时，不能宣称脚本已支持监听。旧入口保持原语义，迁移示例先于弃用。

## P0 契约

1. Document 查询当前逻辑树。ID 精确匹配，重复时取树序第一项。选择器列表按树序去重，querySelectorAll 返回静态成员。无匹配与语法错误分开。标准入口的非法语法产生 SyntaxError。宿主子集可统一报告 UnsupportedSelector。引用绑定实例，移除、重排和复用必须测试。模板 ref、native-ref 与 HTML id 分离。
2. DOMRect 使用逻辑 CSS 像素，x/y/width/height 与四条边一致，负尺寸取最小和最大端点。getBoundingClientRect 要求当前视口坐标、变换后边框盒并集、滚动和空盒规则。上一帧、变换前或依赖可见性的记录仅作为布局快照，缺失不得伪造零矩形。
3. focus、blur 与 activeElement 必须满足同步可观察性并遵循 HTML 焦点步骤。滚动区分绝对位置、相对位移、对齐、边界及平滑时序。文本选区按照 UTF-16、方向、裁剪和控件适用性验收。原生异步队列必须显式返回票据，拒绝、取消和完成分开处理。
4. EventTarget 以目标、事件类型、回调身份和 capture 判重与解绑。once 在回调前移除，passive 不允许取消默认行为。按阶段快照，移除立即生效。验证嵌套派发、停止传播、卸载及默认行为。工作线程收到的副本不能事后取消 UI 线程事件。
5. 浏览器对照使用同一场景记录顺序、结果和异常。原生 Rust、QuickJS、V8 分别记录实际结果，未运行项必须标注。同步读写、缩放、滚动、变换、虚拟化和重新挂载均须包含反例。

## 实施顺序

先交付可验证的挂载查询、几何值和同步路由内核。再对接逻辑树、布局刷新及脚本派发边界。P1 依次验收树导航、CSSOM、观察器、帧与定时器、剪贴板、动画和 Canvas2D。P2 先确定声明式协调器与命令式子树的所有权，之后评估 MutationObserver 和动态增删。暂缓 innerHTML。

## S0–S5 实施记录

各阶段按可验证范围发布。下表记录当前入口及已知边界，调用前可用 `ruvue api 方法名 --json` 核对当前构建。

| 阶段 | 可执行入口 | 验收范围 |
|---|---|---|
| S0 | ruvue api、capabilities、types/ruvue.d.ts | 同一 CLI 提供挂载 API 清单和单项说明，未知名称给出诊断 |
| S1 | MountedDocument、ElementRef | 挂载树查询子集、稳定实例编号、无 ID 节点、祖先和静态结果 |
| S2 | DomRect、layoutRect、activeElement、queue 系列 | 变换前最近布局、焦点快照和异步请求。同步重排与完整视口盒未支持 |
| S3 | events::Router、syntheticEvents | Rust 同步路由和工作线程本地合成事件共享阶段顺序。真实输入仍使用模板 |
| S4 | StyleSnapshot、watchLayout、Tasks、ruvue/timers、queueAnimation | 只读样式、轮询观察、宿主时钟和关键帧。保留独立宿主命名与时序 |
| S5 | [浏览器对照](../tools/web-contract.py)、[类型验收](../tools/web-api-contract.ts)、[多引擎场景](../tools/host-api.py) | 有限合约对照。没有覆盖浏览器全部 Web Platform Tests |

执行方法和 Rust、JS、TS 对照表见[脚本接口](script-api.zh-CN.md)。
