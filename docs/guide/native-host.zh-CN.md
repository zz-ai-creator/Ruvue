# 原生宿主 API

[English](native-host.md) · [文档](../README.zh-CN.md) · [Web API](../web-api.zh-CN.md)

在组件动作中通过 `&mut Tasks<Self>` 访问当前窗口。用 `tasks.host().document()` 查询已挂载元素。元素可能已卸载，布局结果也可能尚未返回，读取时要处理 `None`。窗口命令进入队列，提交命令后不能假定布局已经更新。

## 选区、撤销和延迟保存

在 `A🙂B` 中，表情占两个 UTF-16 码元。用范围 `1..3` 完整替换它，再点 Undo 恢复原值。Schedule 在取得元素边界后安排保存，同名任务会重新计时。

[App.rv](../../examples/host-api/App.rv)

```vue
<template title="Native host" width="400px" height="260px">
    <input id="note" aria-label="Note" v-model="note"/>
    <button @click="edit()">Replace emoji</button>
    <button @click="undo()">Undo</button>
    <button @click="schedule()">Schedule</button>
    <text>Value {{ note }}</text>
    <text>{{ status }}</text>
  </template>

<script lang="rust">
struct State { note: String, status: String }
fn init() -> State { State { note: "A🙂B".into(), status: "Ready".into() } }
impl State {
    fn edit(&mut self, tasks: &mut Tasks<Self>) {
        let host = tasks.host();
        let _ = host.browser_window().and_then(|w| w.set_title(format!("Notes on {}", app::PLATFORM)));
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

```sh
ruvue test examples/host-api/App.rv --scenario examples/host-api/smoke.json
ruvue capabilities --json
```

## 桌面扩展

- [子窗口、消息与关闭请求](../../examples/host-api/Windows.rv)

- [输入、绘制、动画和帧报告](../../examples/host-api/Studio.rv)

- [虚拟行](../../examples/host-api/Rows.rv)

- [集合导航](../../examples/host-api/Collections.rv)

- [局部元素查询](../../examples/host-api/Scoped.rv)

## Electron Lite 桌面窗口

在已挂载的 Rust 组件中使用 `let win = tasks.host().browser_window()?` 和 `let app = win.app()?`。返回 `Result<T, electron::WindowError>`，无桌面端口时为 NotReady。App 由已有宿主事件循环管理，首个原生呈现后就绪。when_ready 接受非阻塞 Rust 回调，就绪后注册时立即执行。句柄克隆不延长原生窗口寿命。WindowId 包含运行批次和序号，显示字符串仅供日志。详见[双窗示例](../../examples/host-api/Windows.rv)。

`BrowserWindow::new(&win, options)` 预留同入口窗口。width 和 height 为 1–16384 的客户区 DIP，默认 800×600。parent 只能指定当前 opener 的 ID，modal 需要 parent。标题禁止 NUL，最多 16384 个 UTF-8 字节，data 最多 65536 字节。每次运行最多 64 个注册项。ChildReady 或 OpenFailed 报告结果。set_content_size 请求逻辑客户区，get_content_size 将最近一次客户区物理尺寸除以窗口缩放。snapshot 的外框物理位置可缺失，不能直接作为跨屏 DIP。命令 Ok 仅表示受理。

close 请求可拦截，guard_close 开启后以 CloseRequested 序号调用 resolve_close。destroy 跳过取消。quit 按创建逆序逐窗请求关闭，取消时停止后续请求，已关闭窗口不会恢复。App::take_events 排空共享的 128 项近期通知，普通末窗产生 WindowAllClosed，主动退出跳过该项。窗口和应用事件各自只有一个消费队列。单窗口监视模式不承诺子窗口和关闭拦截。未提供 Chromium、独立第二事件循环、完整 Electron 退出钩子或外框几何接口。

## 窗口内容与状态

入口模板允许空内容、文本、任意已支持元素、组件和多个相邻节点。宿主提供 html 和 body，无需 main。外层 template 的静态 width、height、title 提供启动参数，导入为组件时不创建窗口。外层 template 的 class、style、事件等仅属于入口文档。导入组件只挂载内容，需要复用的样式和事件写在内容元素上。多根组件不隐式透传属性、事件和结构指令。

根入口可用 `fn init(host: &app::Host) -> State` 在首次投影前选择已编译视图。离线宿主可能返回 NotReady。组件通过 mounted 访问宿主服务。每个窗口的 Worker 和组件实例独立。通过 App::provide 注册应用内唯一的具体类型服务，通过 App::shared 取得 Arc。共享服务不会自动触发重绘。

BrowserWindow::post_message 在创建者与子窗之间移动 WindowMessage。支持 Text、Bytes、Integer、Flag，文本和字节上限 65536 字节。通过 take_events 匹配 WindowEvent::Message。参见 [Windows](../../examples/host-api/Windows.rv) 和 [ChildPanel](../../examples/host-api/ChildPanel.rv)。
