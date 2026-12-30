# 脚本宿主 API

[English](script-host.md) · [类型声明](../../types/ruvue.d.ts) · [机器可读清单](../reference/capabilities.json)

Rust 动作接收 `&mut Tasks<Self>` 时，生成模块会导入 `app`。外部 Rust 模块可用 `ruvue::app`。纯 Rust 无需 VM。JS 和 TS 通过同一窗口命令通道访问宿主。可将声明文件加入 TypeScript 项目。请配套使用同一工作树的 CLI 和运行时。

## 替换选中文字

[App.rv](../../examples/host-api/App.rv) 和 [Script.rv](../../examples/host-api/Script.rv) 将 `A🙂B` 中的 emoji 替换为 x，随后撤销。给原生输入框指定唯一的 `id="note"`。组件 `ref` 和 `useTemplateRef` 保持原语义。

```vue
<template>
  <window title="Script host" width="400px" height="260px">
    <input id="note" aria-label="Note" v-model="note"/>
    <button @click="edit()">Replace emoji</button>
    <button @click="undo()">Undo</button>
    <button @click="schedule()">Schedule</button>
    <text>Value {{ note }}</text>
    <text>{{ status }}</text>
  </window>
</template>

<script lang="rust">
struct State { note: String, status: String }
fn init() -> State { State { note: "A🙂B".into(), status: "Ready".into() } }
impl State {
    fn edit(&mut self, tasks: &mut Tasks<Self>) {
        let host = tasks.host();
        host.window(app::Window::Title(format!("Notes on {}", app::PLATFORM)));
        if let Some(note)=host.document().get_element_by_id("note") {
            note.focus();
            note.set_selection_range(1,3,app::SelectionDirection::Backward);
            note.insert_text("x".into());
        }
    }
    fn undo(&mut self, tasks: &mut Tasks<Self>) {
        if let Some(note)=tasks.host().document().get_element_by_id("note") {
            note.focus();
            note.undo();
        }
    }
    fn schedule(&mut self, tasks: &mut Tasks<Self>) {
        if tasks.host().document().get_element_by_id("note").is_some_and(|e| e.get_bounding_client_rect().is_some()) {
            self.status = "Waiting".into();
            let _ = tasks.debounce("save", 100, |s| s.status = "Saved".into());
        }
    }
}
</script>
```

```vue
<template>
  <window title="Script host" width="400px" height="260px">
    <input id="note" aria-label="Note" v-model="note"/>
    <button @click="edit">Replace emoji</button>
    <button @click="undo">Undo</button>
    <button @click="schedule">Schedule</button>
    <text>Value {{ note }}</text>
    <text>{{ status }}</text>
  </window>
</template>

<script setup lang="ts">
import { currentWindow, document, platform } from "ruvue/host"
import { debounce } from "ruvue/timers"
const note = ref("A🙂B")
const status = ref("Ready")
function edit() {
  currentWindow({ title: "Notes on " + platform })
  document.getElementById("note").focus()
  document.getElementById("note").setSelectionRange(1,3)
  document.getElementById("note").insertText("x")
}
function undo() {
  document.getElementById("note").focus()
  document.getElementById("note").undo()
}
function schedule() {
  if (document.getElementById("note").getBoundingClientRect()) {
    status.value = "Waiting"
    debounce("save", () => { status.value = "Saved" }, 100)
  }
}
</script>
```

## 环境和定时器

- Rust 使用 `app::{PLATFORM, ARCH, FAMILY, DEBUG}`。JS/TS 从 `ruvue/host` 导入 `platform, arch, family, debug`。调试标志反映 Rust 调试断言是否启用。
- Rust 使用 after、every，JS 和 TS 使用 setTimeout、setInterval。延迟范围为 1 至 2147483647 毫秒。
- Rust 的 `tasks.set_timeout_action(key, ms, action)` 按 HTML 嵌套规则安排一次组件动作。0 毫秒延迟取宿主最小正值 1 毫秒。连续嵌套的第七次及以后至少等待 4 毫秒。用 `tasks.cancel(key)` 取消。
- `debounce` 覆盖同键待执行回调并重置期限。`throttle` 保留首次回调，在期限到达时执行，期间再次提交返回 false。Rust 参数顺序为 `(key, ms, callback)`，JS/TS 从 `ruvue/timers` 导入，参数为 `(key, callback, ms)`。跨语言使用 1～2147483647 整数毫秒。不同任务使用不同键，组件卸载时清理。

## 桌面命令

`host.window(app::Window::Title("Notes".into()))` 和 `currentWindow({title:"Notes"})` 的返回值只表示是否入队。窗口管理器决定实际结果。首次呈现后调用，离屏测试拒绝桌面命令。类型声明列出各命令参数。

| 命令 | 含义 |
|---|---|
| title、visible、focus、close、redraw | 当前窗口标题、显隐、聚焦、关闭及重绘 |
| minimize、maximize、restore | 还原操作依次取消最小化和最大化 |
| fullscreen、decorations、resizable、drag | 无边框全屏、装饰、允许调整大小和拖动。拖动须在指针按下期间请求 |
| resize、limits、monitor | 正数逻辑客户区尺寸、可选上下限、显示器序号和逻辑偏移 |
| updateInterval | 后台更新间隔，单位毫秒，零表示不限制 |

Rust 使用 host.read_text() 或 host.write_text(text)，凭请求编号调用 host.take_text_result(id) 一次性取回结果。不再需要时调用 host.cancel_text_request(id)。JS 和 TS 通过 navigator.clipboard.readText() 和 navigator.clipboard.writeText(text) 获取 Promise。仅桌面，每窗口限一个请求，写入上限 1 MiB。

## 元素与事件

通过 `tasks.host().document()` 或从 `ruvue/host` 导入的 `document` 查询当前挂载实例。布局使用最近一次布局计算的逻辑像素。工作线程等待 UI 线程直接执行查询和编辑。滚动与编辑不会强制重排。脚本的 `WebElement.addEventListener` 同步参与派发，非被动监听器可以取消可取消事件。Rust 的 `Subscription::drain` 只读取事后通知。详见[接口与限制](../script-api.zh-CN.md)。

## 输入、图形与动画

下面两个脚本共用第一段的模板和 CSS。点击 Paint 提交一整帧。在后续动作中用 Rust 的 `host.take_result(ticket)` 或脚本模块的 `takeResult(ticket)` 消费一次回执。

```vue
<template>
  <window>
    <button @click="paint()">Paint</button>
    <canvas id="grid" class="box"/>
  </window>
</template>
<style>.box { width: 120px; height: 80px; }</style>
<script lang="rust">
struct State { ticket: u64 }
fn init() -> State { State { ticket: 0 } }
impl State {
    fn paint(&mut self, tasks: &mut Tasks<Self>) {
        if let Some(grid) = tasks.host().document().get_element_by_id("grid") {
            self.ticket = grid.paint(vec![
                app::Paint::FillColor([15, 90, 212, 255]),
                app::Paint::FillRect([0., 0., 100., 60.])
            ]).unwrap_or_default();
        }
    }
}
</script>
```

```vue
<script setup lang="ts">
import { document } from "ruvue/host"
const ticket = ref("")
function paint() {
  ticket.value = document.getElementById("grid")?.native.canvas([
    {fillColor:[15,90,212,255]}, {fillRect:[0,0,100,60]}
  ]) || ""
}
</script>
```

完整示例见 [Rust](../../examples/host-api/Studio.rv)、[TypeScript](../../examples/host-api/StudioScript.rv) 和[输入事件](../../examples/host-api/Input.rv)。同一份 TS 示例去掉类型标注即可用于 JS。

- **输入**。`element.listen(app::Listener::Events)` 和 `el.native.listen("events")` 按序取走本节点的待处理事件，最多保留最近 128 条。支持作用域快捷键、原始接触、触摸手势、鼠标手势和文本拖放。物理快捷键要求宿主提供物理键码。接触与拖放位置使用物理坐标。模板已绑定拖动时，脚本手势不能覆盖原处理器。
- **解绑**。在 CLI 选择带 `listener-lifecycle` 1 的 Ruvis 时，把注册请求返回的票号转成字符串，交给同一元素的 `Listener::Unlisten` 或 `el.native.listen({unlisten:ticket})`。旧票、重复解绑返回 `unchanged`。注册表 Ruvis 0.2.6 支持解绑。节点销毁会清理监听。
- **图形**。`paint` 重放完整 Canvas 帧，`draw` 按 ID 增量修改 Drawing。脚本使用 `id` 单独管理空图形叶，Rust `:source` 保持原所有权。每批最多 4096 条。画布用逻辑像素，Drawing 的 `hit` 在世界坐标查询，`unproject` 把视口点转为世界坐标。`export` 必须放在批尾，输出 PNG 最大 512×512。批次顺序执行，后端失败可能保留此前的修改。`submission` 区分路径和位图，不能据此判断 GPU 已显示。
- **动画**。`el.motion(Motion::Play(animation))` 或 `el.native.motion({play:animation})` 按毫秒播放，平移用逻辑像素，旋转用弧度。各轨道需有 0 和 1 两个端点。`update` 保留时间线，`play` 替换当前脚本动画。支持暂停、恢复、冻结及取消恢复。`sample` 取当前时钟，`presented` 取最近应用值。减弱动态下提交时延迟和时长归零，仅执行一次。`next_frame()` 或 `el.native.nextFrame()` 等待下一次宿主快照，不能用来确认显示器刷新。

## 打开窗口与处理关闭请求

[纯 Rust](../../examples/host-api/Windows.rv) 和 [TypeScript](../../examples/host-api/WindowsScript.rv) 示例可直接运行。先点 Child，再在主窗点 Receive，看到 Ready w1 后点 Send，在子窗点 Receive。窗口各有一份组件状态。

```vue
<template><window><button @click="open()">Details</button></window></template>
<script lang="rust">
struct State { count: i32 }
fn init() -> State { State { count: 0 } }
impl State {
fn open(&mut self, tasks: &mut Tasks<Self>) {
    let _id = tasks.host().open_window(app::OpenWindow {
        title: "Details".into(), size: [420, 440], owned: true,
        modal: false, data: "item-42".into()
    });
}
}
</script>
```

```vue
<template><window><button @click="open">Details</button></window></template>
<script setup lang="ts">
import { openWindow } from "ruvue/host"
function open() {
  const id = openWindow({ title: "Details", size: [420,440], owned: true, data: "item-42" })
}
</script>
```

普通桌面构建在首帧呈现时接通命令端口。每次打开同一入口的新实例，按动作中的 `window_info()` / `windowInfo()` 读取启动数据。尺寸是逻辑像素，每轴 1～16384。`owned` 让父窗关闭时回收子窗，`modal` 还要求 owned 并阻塞父窗输入。独立窗口可以在创建者关闭后继续运行。整组最多同时保留 64 个窗口，含创建中。离线测试、单文档 watch 和专用探针没有此端口。

返回 ID 只表示已提交创建。`take_window_events()` / `takeWindowEvents()` 取走本窗事件，子窗首次呈现产生 `ChildReady` / `childReady`。创建者与直接子窗通过 `post_window` / `postWindow` 双向发文本，返回 true 表示已入队。启动数据和每条消息各限 65536 UTF-8 字节。队列容量 128，达到 127 项即拒绝新消息，连续 Changed 合并，满时可淘汰旧通知。请及时消费，窗口关闭后 ID 失效。

注册表 Ruvis 0.2.6 支持多窗口和桌面事件。使用本地源码时，以下操作要求声明 `desktop-events = 1`。先查 `windowInfo()?.desktopEvents`，缺少能力时状态返回空，查询及拦截返回 false。`query_window()` / `queryWindow()` 异步请求 Snapshot，`window_state()` / `windowState()` 读取最近观测。位置与客户区大小是物理像素，最小化时尺寸可能为零。显示器序号限本次快照，平台未知状态为空。

`guard_close(true)` / `guardClose(true)` 开启拦截。系统关闭或 `request_close()` / `requestClose()` 触发待决请求。从 WindowInfo 读取 pending_close / pendingClose，传给 `resolve_close(id, allow)` / `resolveClose(id, allow)`。示例点 Guard、Request 后，Keep 否决或 Approve 允许。请求待决时请确保仍能执行处理动作，隐藏窗口没有绘制保证。直接 Close 和父窗级联关闭绕过拦截。

## 虚拟列表、网格与性能报告

[可运行 Rust 示例](../../examples/host-api/Collections.rv)和 [TS 示例](../../examples/host-api/CollectionsScript.rv)依次点击 Load、Locate、Inspect、Report。Reset 和 Verify 检查空表与关闭诊断。给列表预留空的 `<div id="rows" class="view"/>`，用 CSS 明确宽高。避免再声明滚动容器、子节点或交互角色。以下片段分别放入连续的事件处理器，Rust 状态保留 `stats: u64`，TS 可用 ref 保存票据。

```rust
// Inside a Rust action with tasks: &mut Tasks<Self>
let host = tasks.host();
if let Some(list) = host.document().get_element_by_id("rows") {
    list.profile(true);
    list.collection(app::Collection::Rows(vec![
        (42, 24., "First".into()), (9, 32., "Second".into())
    ]));
}
// In a later action after layout
if let Some(list) = host.document().get_element_by_id("rows") {
    list.collection(app::Collection::Seek(9));
    self.stats = list.report().unwrap_or_default();
}
// After the host processes the request
if let Some(app::Reply::Data(report)) = host.take_result(self.stats) {
    let json = report.to_string();
}
```

```ts
import { document, takeResult } from "ruvue/host"
const list = document.getElementById("rows")
list.native.profile(true)
list.native.collection({rows:[[42,24,"First"],[9,32,"Second"]]})
// After layout
list.native.collection({seek:9})
const ticket = list.native.report()
// After the host processes the request
const reply = ticket && takeResult(ticket)
if (reply && reply.status === "data") {
  const json = JSON.stringify(reply.value)
}
```

- Rust 用 `WebElement::collection`，TS / JS 用 `native.collection(…)`。使用 `id` 时通过 `document.getElementById` 查找。请求被拒绝时没有票据或稍后返回 Rejected。引用只对当前挂载有效。首轮安装后等待布局再定位，移动后等待下一次布局再查挂载。
- `Rows` 整批替换最多十万行。每项是唯一 u32 键、逻辑高度和文字。`Row(key)` 查询当前索引、起始偏移和是否挂载。`Seek(key)` 或 `SeekIndex(index)` 移至行首，末尾按真实范围夹紧。查询可以命中离屏键。挂载含预挂载，不能证明未遮挡。此接口提供原生文字行，自定义组件继续使用模板循环。
- `Grid {name,size,tracks}` 创建一次。地址为从零开始的 [行,列]，尺寸为两个轴的数量，各不超过一百万。轨道为逻辑高宽。`Cells` 写稀疏文本，空串删除，每批最多 4096 个不同地址，最多保留 65536 个非空格。列表和网格各限 4 MiB 文本，每条 4096 UTF-8 字节。`Freeze` 指定冻结行列数，`Resize(axis,index,size)` 的轴 0 为行、1 为列。`Select` 接受左闭右开的矩形或空值。`Reveal` 最小滚动，`Cell` 读取离屏标签、挂载、冻结、轨道和选区，`Hit` 将窗口物理像素映射到地址。TS 枚举用小驼峰键，详见类型声明。
- `MeasureRows(vec![(key, height)])` 接收最多 4096 个不重复键的实测逻辑高度。整批校验后保留顶部键和行内偏移，受末端夹紧限制。失效键拒绝整批，重复提交相同高度返回 Unchanged。`Row` 返回更新后的 `height`。宿主不重传文字，渲染器仍按批重建高度索引。
- `MergedGrid {name,size,tracks,merges}`（TS 使用 `mergedGrid`）在创建时接受最多 1024 个互不重叠的左闭右开区域。区域成员共享左上角的文字。用两个成员地址写入同一区域会导致整个 `Cells` 批次被拒绝。`Cell` 保留查询地址及其轨道尺寸，文字和挂载状态取合并区域。
- `profile(true)` 为当前窗口开启逐帧统计，`report()` 取最近一次完成的宿主帧。`requests` 和 `failures` 从开启时累计已处理的非延迟请求及其中的失败，入队前拒绝和延迟票据不计。`frame` 是宿主快照序号。`ns` 内文字绘制属于绘制子项，桌面 present 包含窗口处理，离线为 null。`resources` 仅含文本缓存条目、软件绘制缓存字节和图片待处理标志。报告不含文字、路径或原始输入。导出得到 JSON 字符串，由应用决定存储位置。`profile(false)` 清除报告，后续 report 返回 Rejected。
