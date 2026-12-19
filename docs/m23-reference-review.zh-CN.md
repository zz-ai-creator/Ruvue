# M23.2 只读上下文与引用复审

[用法](native-views.zh-CN.md#rust-组件引用)及[生命周期记录](m23-lifecycle-review.zh-CN.md)。

上下文在模板编译时按渲染祖先解析成站点与读取编号。表达式和监听器仍使用词法所有者。读取加入增量依赖，最近提供者类型不符直接诊断。上下文仅支持有类型的标量快照。

引用按声明方身份、行键、代次、引用名区分。子组件显式返回 Exposed，宿主确认视图后更新父组件的 Option 快照，随后执行生命周期回调。无引用模板跳过快照收集。含引用的模板每次发布求值并比较快照，数据规模成本留待 M25 测量。同名引用数组、动态服务对象、元素命令和跨语言句柄未覆盖。

- `cargo test --workspace --locked` 重跑 173 通过、38 默认忽略。首次负例测试将父文件写入子组件路径，分离 App.rv 与 Counter.rv 后重新验证私有字段、类型和重复名称拒绝。`cargo clippy --workspace --locked --all-targets -- -D warnings` 通过。
- `cargo test -p ruvue-cli --locked --test rust_views native_task_scenarios -- --ignored --test-threads=1` 通过。14 个原生场景 × 两种主题 × 两档倍率，均断言 Rust、native、requiresVm=false 和无诊断。上下文场景每组 5 步，引用场景每组 12 步，覆盖插槽遮蔽、动态更新、挂载时读取、隐藏、卸载与重建。
- 尚未据此验收跨包组件、混合语言及整个 P0。
