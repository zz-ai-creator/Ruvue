# 标准事件与 Web 封版集成复审

复审对象为 Ruvue 本地 72db594，基于 02c7a93 和 91d6a80。原生联合验证使用 Ruvis 141f46d。工作树独立于 CSS、编译器及 Web API 主线。事件契约仍标记 partial。

## 架构判断

- E0 由 Rust Router 保存逻辑路径和监听器。原生预派发在 UI 线程同步决定默认动作。模板静态修饰符可以取消默认动作，排入 Worker 的快照没有事后撤销权。纯 Rust 路由不要求创建脚本 VM。静态宿主和 RVUI 共享事件字段顺序，新增 movementX、movementY 追加在 relatedTarget.id 后面。
- E1 每个窗口按指针身份保存上一逻辑位置。取相邻整数坐标之差，取消及非鼠标终止时回收。边界和捕获事件清零位移。模板、动态 v-on 和脚本共用原生滚动与接收槽。最后一个订阅撤销且模板不再需要时才注销。仍需单独验证跨窗口屏幕坐标、捕获目标的 padding 边缘坐标以及不可查询坐标的公开语义。
- E2 编辑结果、选区变更和剪贴板访问分别处理。联合测试用隔离剪贴板，不能证明操作系统授权或真实 IME 命令顺序。表单数据的跨 Worker 限制见[标准草案](events-standard.zh-CN.md)。
- E3 拖放从源和接收方分别取样，最终操作依据释放时的接收结果。跨 Scene 验证不代表跨进程系统拖放。普通元素 Popover 仍在独立 CSS 分支。这里验证了取消和合并通知，不能据此将 beforetoggle 标成完整接入。
- E4 首次呈现前注册的脚本帧回调在首个视口信号投递，与组件卸载和跨作用域取消共用登记表。失去已观察的盒只报告一次零尺寸。订阅结束不会重复投递。隐藏和滚出需要区别处理，只有 draw 节点的布局查询无法区分两者。Ruvis 872a25b 在边缘相触时报告 N0，141f46d 的几何接口通过原 Y0 断言。资源 abort 仍仅路由层可用。

## 验证和性能

实验日志位于本工作树 target 目录，不随源码分发。

| 检查 | 结果与证据 |
| --- | --- |
| 工作区 | suite5.log 448 通过，50 忽略。fmt 与严格 Clippy 通过。此前并行测试一次 accepted_operation_cannot_report_a_false_timeout 失败，未改 150 ms 时限，隔离和工作区重跑通过，未确认调度根因 |
| 文档和类型 | docs-final.log 218 份，68 种事件的 1413 项 TS 字段检查通过。types/ruvue.d.ts 与 02c7a93 一致 |
| Web 封版 | seal-web2.log 与 seal-web3.log 通过。后者 CLI 取自 a0e501e。两个引擎各交付 1025 个独立尺寸观察回调，原生 1024 个帧回调。观察与动画共用登记表，新增观察时总量上限 2048，新增动画时仍检查 512。需继续检查混合负载的资源公平性 |
| 生命周期 | 初次热更新实窗 8 次保存，seal-watch.log 同进程同窗口，P50 109 ms、P95 188 ms。72db594 再跑 8 次，watch-final.log 同进程同窗口，P50 172 ms、P95 326 ms。并行任务和缓存未隔离，不作版本趋势推断。布局夹具在重挂同帧保留前值，推进 16 ms 后断言新值，两引擎各 1×、2× 通过 |
| 事件对照 | move-*.log 三档缩放共 30 组，move-browser.log Chrome 原生及 Vue 6 组。clip4.log 15 组。joint-seal.log 原生 18 项。m38-*.log 三种运行方式通过，列表范围取末行实际偏移加高度减视口高度，显式推进帧 |
| 路由成本 | event-cost.log 使用 Release，8 个监听器，101 批各 1000 次派发，808000 次回调。批均单次耗时中位 1481 ns、P95 1793 ns。没有计入窗口输入、跨线程、脚本、布局、绘制和显示。不据此推断端到端时延或版本增益 |

## 未关闭的验收项

1. Observe 和 IntersectScroll 各有 Rust、TS、JS 三个历史夹具。公开 Web 契约未包含 contentRect、设备内容盒、显式元素根和正 rootMargin。原始浏览器向量保留，不能用边框盒或视口近似通过。当前这六个调用方仍待处置。
2. Chrome 159.0.8154.108 重新运行 tools/events 下四组对照。wheel.py 在 CDP 1.25× 的滚动结果为 35，预期 28，同脚本 --native-scale 通过。component_emit.py --reactive-capture 输入 a 后标题仍空，composed.py 记录 submit 为 true 而契约要求 false，motion_edges.py 的 ::after 在延迟 200 ms 后取消，浏览器记 250 ms 而断言要求 50 ms。保留失败，未按浏览器结果改写标准。Ruvue 在默认缩放下 Wheel、ReactiveCapture、AnimationPseudo 三个场景各 10 种组合通过，分别见 final-Wheel.log、final-ReactiveCapture.log、final-AnimationPseudo.log。
3. 普通 Popover 与 CSS 分支合并后需复核匿名盒投影、单槽原始输入、逻辑父链和关闭后的焦点。在此之前保持分支隔离。
4. 72db594 同修订已重跑实窗 watch 和 web-seal.py 全套，见 watch-final.log 与 seal-web-final.log。旧注册表缺少预派发能力，应给出明确诊断。不得为通过测试引回已删除的事件名。
