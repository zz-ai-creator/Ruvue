# 原生宿主 API

[English](native-host.md) · [文档](../README.zh-CN.md) · [Web API](../web-api.zh-CN.md)

在组件动作中通过 `&mut Tasks<Self>` 访问当前窗口。用 `tasks.host().document()` 查询已挂载元素。元素可能已卸载，布局结果也可能尚未返回，读取时要处理 `None`。窗口命令进入队列，提交命令后不能假定布局已经更新。

## 选区、撤销和延迟保存

在 `A🙂B` 中，表情占两个 UTF-16 码元。用范围 `1..3` 完整替换它，再点 Undo 恢复原值。Schedule 在取得元素边界后安排保存，同名任务会重新计时。

[App.rv](../../examples/host-api/App.rv)

```vue
<template>
  <window title="Native host" width="400px" height="260px">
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
        host.browser_window().set_title(format!("Notes on {}", app::PLATFORM));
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
