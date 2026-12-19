# M23.2 Rust 生命周期阶段复审

[钩子签名与示例](native-views.zh-CN.md#rust-生命周期)。视图同步成功后由宿主确认提交，行为线程处理 mounted 与 props_changed，后续更新最多连续提交 64 次。卸载路径先取消实例任务，按子到父释放。未声明钩子的组件跳过生命周期调度。

- `cargo test --workspace --locked` 本轮初次运行 170 通过、38 忽略。补充循环保护用例后单跑 `native_transactions` 12 项通过。工作区全目标严格 Clippy 通过。
- `native_task_scenarios` 显式执行通过。lifecycle 独立场景在两主题、两倍率、全量与增量模式共 8 × 24 步通过。v-show 隐藏仍运行定时器，v-if 卸载后旧任务不再写入新实例。
- `tools/check-rust-watch.ps1 -Lifecycle` Windows 实窗通过。重复 ID probe1 被拒绝，同一窗口随后应用修订 2、3，最终显示 `Panel 2 AB 3, Local 1`。桌面 smoke 正常退出。

本次验证限 Rust 生命周期。上下文、公开引用、跨包和混合组件仍需独立验收。
