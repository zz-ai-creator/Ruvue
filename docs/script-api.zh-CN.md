# 脚本 API 标准化与挂载查询

以 [事件规范](events-standard.zh-CN.md) 的 HTML、DOM、Vue 分工为准。纯 Rust 直接使用 Tasks::host，无需 VM。JS 和可擦除类型的 TS 共用 ruvue/host，查询、选择器校验和请求入队均由同一个 Rust Host 执行。查询 API 属于宿主快照扩展。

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
| focus | queueFocus | 请求焦点 |
| scroll_to / scroll_by | queueScrollTo / queueScrollBy | 绝对或相对逻辑单位，有限数值，取决于原生滚动轴能力 |
| queue_selection | queueSelection | 编辑器锚点与焦点，UTF-16 码元偏移。密码框不可读，越界或拆分代理对的偏移可能在执行时被拒绝 |

查询仅覆盖已挂载并发布 id 的元素。native-ref 继续用 elements 获取，未物化的虚拟行不可查询。选择器只接受两端可带 CSS 空白的 `#[A-Za-z_][A-Za-z0-9_-]*`，其他语法返回 UnsupportedSelector 或抛出 RangeError。任意非空 ID 请用 getElementById。JS 仅接受字符串。对比引用应使用 token，包装对象不保证相等。

首次获取入口会开启跟踪。在宿主首次发布前查询为空。每次调用读取最近一次发布的数据，不强制布局，不保证跨调用处于同一帧。静态结果固定成员，snapshot() 仍读取最新发布值。引用按名称和挂载实例定位，卸载后读取和入队失败，同名新节点不会继承旧请求。

写操作返回票据，无法入队时返回 None 或 null。稍后通过 take_result 或 takeResult 一次性消费结果，最多保留 256 条。入队成功不保证执行成功，立即重新查询可能仍见旧状态。示例见 [Rust](../examples/host-api/Scoped.rv) 与 [TS 和 JS 共用脚本](../examples/host-api/ScopedScript.rv)。

## 后续验收顺序

1. P0 先验证挂载顺序与逻辑树顺序、无 ID 节点身份、组件边界及虚拟化，再扩展选择器。核对滚动、变换、裁剪、缩放下的视口边框盒后再定义 DOMRect。现有 bounds 保留原始含义。焦点切换、blur、选区方向、滚动对齐和事件解绑需与事件分支共用路由，验证捕获、冒泡、取消和默认动作时序。
2. P1 先验证树导航与计算样式的快照边界。classList 需定义与模板重渲染的冲突处理。观察器、动画帧及定时器需验证交付顺序和卸载取消。剪贴板、动画及 Canvas2D 按错误、权限和状态模型逐项验收。
3. P2 声明式树由模板协调器持有。动态增删会影响键、组件清理及事件路径，先评估独立命令式子树和变更记录来源，再考虑 MutationObserver。暂缓 innerHTML。

桌面窗口、显示器、Drawing、Surface、GPU、虚拟网格、诊断和 Tasks 保留原生接口。以上计划不依赖修改 Ruvis。
