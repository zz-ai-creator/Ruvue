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

`show()` 依次请求显示和聚焦，`hide()` 请求隐藏，`focus()` 只请求聚焦。`maximize()` 请求显示并最大化，不显式聚焦。第二步被拒绝时第一步仍可能生效。`restore()` 仅解除最小化，取消最大化用 `unmaximize()`。`set_resizable(bool)` 控制交互缩放。系统有权拒绝聚焦等操作。

`is_visible()`、`is_focused()`、`is_minimized()`、`is_maximized()` 和 `is_full_screen()` 读取最近的系统快照，缺失返回 Unavailable。需要更新时调用 `query_snapshot()` 并等待 Snapshot。相邻快照中已知状态变化才产生对应 WindowEvent。Resize 表示客户区、外框物理尺寸或缩放变化，Move 对应外框物理位置变化。未提供标题回读。`get_parent_window()` 和 `get_child_windows()` 只返回注册表中的直接所有权关系，包含已预留的子窗，独立窗口的 opener 不算父窗。

close 请求可拦截，guard_close 开启后以 CloseRequested 序号调用 resolve_close。destroy 跳过取消。quit 按创建逆序逐窗请求关闭，取消时停止后续请求，已关闭窗口不会恢复。App::take_events 排空共享的 128 项近期通知，普通末窗产生 WindowAllClosed，主动退出跳过该项。窗口和应用事件各自只有一个消费队列。单窗口监视模式不承诺子窗口和关闭拦截。未提供 Chromium、独立第二事件循环、完整 Electron 退出钩子或窗口定位动画。

## 原生菜单、托盘与主题

从 `ruvue::electron` 引入 Menu、MenuItem 和 Tray。Windows 示例见 `examples/host-api/Windows.rv`。调用 `Menu::build_from_template(items)?.popup(&win)?` 只确认入队。单层菜单含 1 至 128 项，非分隔项使用唯一正整数 ID（最大 2147483647）和非空白标签（最多 256 字节，无控制字符）。分隔项用零 ID、空标签和禁用状态，不能相邻或位于首尾。读取 MenuClosed 的 selection，取消时为 None，失败看 MenuFailed。

每窗最多一个 `Tray::new(&win, rgba)?`，传入 32×32 RGBA8 字节并保留句柄。等待 TrayReady 或 TrayFailed，使用 set_tool_tip（最多 127 个 UTF-16 单元，不含 NUL）、set_context_menu（None 清除），监听 TrayClick、MenuClosed 和 TrayRemoved。destroy、释放句柄或关闭窗口会撤销图标。无后台驻留。

`win.native_theme().should_use_dark_colors()?` 返回最近观测，未知时返回 Unavailable。通过 NativeThemeUpdated 监听已知值变化。

## 显示器和窗口几何

通过 `let screen = win.screen();` 获取窗口关联的 Screen。使用 `get_primary_display()`、`get_all_displays()`、`get_display_nearest_point(Point { x, y })` 或 `get_display_matching(rect)` 查询。Point 与 Rectangle 位于 `ruvue::electron`。Display 提供 `id()`、`bounds()`、`scale_factor()` 和 `work_area()`。工作区、光标和外框设置缺少驱动能力时返回 Unsupported，已支持但缺少观测时返回 Unavailable。Windows 的 `get_cursor_screen_point()` 返回最近观测的指针位置。需要刷新时调用窗口的 `query_snapshot()` 并等待 Snapshot。

`get_bounds()`、`get_position()`、`get_size()` 读取外框，`get_content_bounds()` 读取客户区。以上几何量为整数 DIP。`get_content_size()` 保留浮点精度。Windows 的 `set_bounds(Rectangle { x, y, width, height })` 要求全部字段，`set_position(x, y)` 和 `set_size(width, height)` 可独立调用。坐标允许负数，宽高各 1–16384 DIP。成功仅代表请求已提交，系统可能调整结果。其他平台的外框写入返回 Unsupported。参见[坐标和身份约束](../architecture/ap-model.zh-CN.md)。

## 窗口内容与状态

入口模板允许空内容、文本、任意已支持元素、组件和多个相邻节点。宿主提供 html 和 body，无需 main。外层 template 的静态 width、height、title 提供启动参数，导入为组件时不创建窗口。外层 template 的 class、style、事件等仅属于入口文档。导入组件只挂载内容，需要复用的样式和事件写在内容元素上。多根组件不隐式透传属性、事件和结构指令。

根入口可用 `fn init(host: &app::Host) -> State` 在首次投影前选择已编译视图。离线宿主可能返回 NotReady。组件通过 mounted 访问宿主服务。每个窗口的 Worker 和组件实例独立。通过 App::provide 注册应用内唯一的具体类型服务，通过 App::shared 取得 Arc。普通共享服务不会自动触发重绘。

BrowserWindow::post_message 在创建者与子窗之间移动 WindowMessage。支持 Text、Bytes、Integer、Flag，文本和字节上限 65536 字节。通过 take_events 匹配 WindowEvent::Message。参见 [Windows](../../examples/host-api/Windows.rv) 和 [ChildPanel](../../examples/host-api/ChildPanel.rv)。

## 跨窗口响应式状态

窗口内的输入框、选中项和弹窗状态保留在各自的 State。跨窗口共享的业务数据可放在同一个 Rust 结构体中，每个独立变化的字段使用 `ruvue::app::Signal<T>`。由根窗口通过 `app.provide(Arc::new(store))` 注册一次，其他窗口用 `app.shared::<Store>()?` 获取。无需全局单例。参见 [窗口订阅](../../examples/host-api/Windows.rv) 和 [面板写入](../../examples/host-api/ChildPanel.rv)。

- 模板读取 Rust getter 时，`get()` 克隆当前值，`snapshot()` 返回共享的不可变 Arc。每次重新求值按实际读取更新依赖。初始化、事件和普通 Rust 读取不会建立订阅。
- `set(value)` 按 PartialEq 去重，返回是否发生变化。比较须无副作用，并发写入时可能重复比较。`update(|v| ...)` 在锁内修改，返回后始终通知。回调及其中的 Clone 和 Drop 必须短小，不可获取其他锁、访问信号或执行可能 panic 的操作。
- `app::batch(|| ...)` 将当前线程的通知推迟到最外层结束。写入即时可见，其他线程仍能读取和更新。需要原子一致性的字段放入同一个 Signal。
- 首次订阅占用该视图任务容量中的一个通知槽。所有组件与列表行共用，容量耗尽时投影返回 Busy。收到通知后 Worker 按字段失效，读取最新值，中间值可能合并。组件卸载后自动退订。需要逐条交付的命令使用 WindowMessage。
