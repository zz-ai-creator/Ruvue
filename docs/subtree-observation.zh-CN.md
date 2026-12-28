## 观察元素子树

在挂载后取得根元素，保留观察器并在 WebSource::Layout 回调中调用 take_record()。读取会消耗记录，返回 Some 时应重新读取当前 DOM。完整场景见 tools/events/Subtree.rv。仅需根下直接子项顺序时使用 ObservationKind::ChildList。

```rust
let observer = node.observe(app::ObservationKind::Subtree {
    attribute_filter: vec!["disabled".into()],
}).unwrap();
```

Subtree 比较根和所有逻辑元素后代。增删、重排、换父或过滤属性值变化会产生通知。空过滤列表只观察结构。支持小写 disabled、tabindex、role、id 和具体 data-* 名称，至多 32 项。disabled 使用宿主的 HTML 禁用状态。订阅时建立初始快照，首帧无变化时不通知。任务取消或目标卸载后，重新挂载的同名元素需要重新订阅。

这是按呈现周期合并的 Rust 观察接口。只报告已提交状态的差异，同一周期内改动又恢复时可能没有记录。没有逐操作 MutationRecord、oldValue、文本节点或微任务投递保证。每次采样遍历挂载顺序并检查逻辑祖先，适合局部容器。
