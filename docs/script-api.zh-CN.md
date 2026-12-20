# 脚本 API 标准化与挂载查询

运行 `ruvue api querySelector --json` 查看单项契约。运行 `ruvue api --json` 列出挂载 API。参阅 [Web API 标准化规范](web-api-standard.zh-CN.md) 和同版本 `ruvue capabilities --json` 的 `scriptHost.mountedDocument`。以 [事件规范](events-standard.zh-CN.md) 的 HTML、DOM、Vue 分工为准。纯 Rust 直接使用 Tasks::host，无需 VM。JS 和可擦除类型的 TS 共用 ruvue/host，查询、选择器校验和请求入队均由同一个 Rust Host 执行。查询 API 属于宿主快照扩展。

## 已实现的 P0 子集

```rust
let doc = tasks.host().mounted_document();
if let Some(editor) = doc.get_element_by_id("editor") {
    let ticket = editor.focus();
}
```

以下代码适用于 JS 和 TS，在挂载后的回调中调用 edit。

```js
import { mountedDocument, takeResult } from "ruvue/host"
function edit() {
  const editor = mountedDocument.querySelector("#editor")
  return editor?.queueFocus() ?? null
}
```

| Rust | JS / TS | 契约 |
|---|---|---|
| get_element_by_id | getElementById | 非空 id 字符串精确匹配，取挂载顺序第一项。无结果返回 None 或 null |
| query_selector | querySelector | 同上，接受下述选择器子集 |
| query_selector_all | querySelectorAll | 按挂载顺序返回静态 Vec 或数组，保留重复 ID |
| matches / closest | matches / closest | 当前节点匹配及向上寻找，包含自身 |
| parent_element | parentElement | 当前挂载父元素，根节点无父元素 |
| active_element | activeElement | 最近发布的焦点，未聚焦时为空，无 body 回退 |
| layout_rect | layoutRect | 变换前的逻辑布局矩形快照 |
| focus | queueFocus | 请求焦点 |
| scroll_to / scroll_by | queueScrollTo / queueScrollBy | 绝对或相对逻辑单位，有限数值，取决于原生滚动轴能力 |
| queue_selection | queueSelection | 编辑器锚点与焦点，UTF-16 码元偏移。密码框不可读，越界或拆分代理对的偏移可能在执行时被拒绝 |

## S1 查询和身份

查询覆盖已发布的挂载节点，包括没有 id 的节点。native-ref 继续用 elements 获取，未物化的虚拟行不可查询。选择器支持 ASCII 标识符、标签、星号、#id、.class、[id]（非空 ID）、复合条件、空格后代、> 子代和逗号列表。最多 4096 个 UTF-8 字节，不支持转义、其他属性或伪类。列表结果按挂载顺序去重。元素查询只返回后代，选择器匹配可使用作用域外的祖先。标签忽略 ASCII 大小写，类名与 ID 精确匹配。任意非空 ID 可用 getElementById。JS 只接受字符串，错误为 TypeError。非法或超出子集的选择器返回 Rust UnsupportedSelector 或 JS RangeError（RUVUE-DOM-0012）。

JS 对比引用用 token，包装对象不保证相等。RVUI v4 保存类名及开关条件。无类元数据仍按原条件写 v2/v3。旧视图不含类名，使用类查询前须重新编译。

首次获取入口会开启跟踪。在宿主首次发布前查询为空。每次调用读取最近一次发布的数据，不强制布局，不保证跨调用处于同一帧。静态结果固定成员，snapshot() 仍读取最新发布值。引用按名称和挂载实例定位，卸载后读取和入队失败，同名新节点不会继承旧请求。

写操作返回票据，无法入队时返回 None 或 null。稍后通过 take_result 或 takeResult 一次性消费结果，最多保留 256 条。入队成功不保证执行成功，立即重新查询可能仍见旧状态。示例见 [Rust](../examples/host-api/Scoped.rv) 与 [TS 和 JS 共用脚本](../examples/host-api/ScopedScript.rv)。

## S2 几何与编辑

layoutRect() 输出 x、y、width、height、left、top、right、bottom，包含滚动偏移和弹窗定位，不含变换或像素对齐。无绘制记录时可能为空。不能用作同步 getBoundingClientRect。滚动轴、编辑器有效性和选区边界由原生执行结果决定。用 snapshot().selection 读取最近的 UTF-16 偏移。没有同步 blur、焦点回读、选区裁剪或方向保证。

## S3 事件

真实输入使用模板 @click 等监听。Rust UI 线程的 events::Router 支持 EventListener::new、add_event_listener、remove_event_listener 和 dispatch_event。克隆同一个 EventListener 保持身份。目标、类型、回调与 capture 相同的注册保留第一次的 once 和 passive。卸载将移除监听，回调执行前移除 once，取消成功时派发返回 false。见 [Rust 测试](../crates/ruvue-runtime/tests/event_target.rs)。

JS 和 TS 的 element.syntheticEvents 仅用于当前工作线程作用域内的手动派发。dispatchEvent 接受 {type, bubbles, cancelable}，没有浏览器 Event 对象、默认动作或真实输入回调。Rust 产生路径和阶段，脚本按阶段调用函数。监听器异常会传给调用方。移除时使用原函数和相同 capture。节点失效后不可派发，长期存活的组件应显式解绑。工作线程无法事后取消原生事件。

## S4 样式、观察与动画

| Rust | JS / TS | 可用范围 |
|---|---|---|
| class_list | classListSnapshot | 去重的只读类名快照，写操作通过模板绑定 |
| style_snapshot | styleSnapshot | 当前样式变体的 opacity 与 zIndex，未采样合成器动画 |
| observe_layout | observeLayout | 一次读取矩形与视口相交面积比例。忽略祖先裁剪、遮挡及视觉变换 |
| Tasks::watch_layout | watchLayout | 在组件时钟上轮询。首次采样及变化时通知，失去矩形时为空。间隔 1 至 2147483647 毫秒 |
| Tasks::cancel | watchLayout 返回的函数 | 取消订阅，组件销毁时清理 |
| Tasks::after / every | ruvue/timers 的 setTimeout / setInterval | 原生计时，工作线程执行脚本。仅支持正整数毫秒，取消用 cancel 或对应 clear 函数 |
| animate / request(Action::Motion) | queueAnimation / queueMotion | 宿主关键帧及暂停、继续和取消，返回票据 |

Tasks::after_frame 是帧后回调。没有同步 CSSOM、浏览器 ResizeObserver / IntersectionObserver 交付时序、requestAnimationFrame 或 Web Animations 时间线。

## S5 验收

运行 `tsc --strict --target ES2020 --noEmit tools/web-api-contract.ts` 验证代码生成的正例和反例。运行 `python tools/web-contract.py --browser 浏览器路径` 比较 Chromium 与纯 Rust 的 10 个选择器、重复 ID、closest、负尺寸矩形、事件顺序与取消结果。脚本只加载本地夹具。运行 `python tools/host-api.py target/debug/ruvue.exe` 对照原生 Rust、QuickJS 和 V8，使用支持事件路由的现有 Ruvis 路径。运行 `python tools/docs.py target/debug/ruvue.exe --check` 校验清单、声明和文档。对照未覆盖渲染像素或完整浏览器兼容性。

桌面窗口、显示器、Drawing、Surface、GPU、虚拟网格、诊断和 Tasks 保留原生接口。动态修改树与 innerHTML 暂缓。
