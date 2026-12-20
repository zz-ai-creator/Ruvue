# External Rust rows / 跨包 Rust 数据行

Run from the Ruvue worktree with a checkout of RV-Explorer.

~~~sh
python tools/m36/verify.py target/debug/ruvue.exe ../RV-Explorer
~~~

Use the same Rust path in the declaration and the vector item type, including any dependency alias. The declaration belongs at module scope in the Rust script. Only named scalar columns are exposed. Use a stable key. Projected fields are read-only. Apply changes through Rust actions. Cargo checks the actual fields and types. Changing this declaration changes Rust code.

在 Rust 脚本模块顶层声明列。声明路径须与向量元素使用相同的写法，包括依赖别名。只公开声明的标量列，使用稳定键。投影列只读，通过 Rust 动作修改数据。Cargo 检查真实字段和类型。修改列声明会改变 Rust 代码。

~~~rust
view_columns!(explorer::Row { id: String, name as title: String, path: String });
~~~

See [Rows.rv](Rows.rv). The probe verifies two CLI scenarios using one cached executable, malformed contracts, and a Cargo consumer including a stale field. It does not measure live reload or large-list projection cost.

见 [Rows.rv](Rows.rv)。脚本用同一缓存宿主运行两组 CLI 场景，验证错误契约和 Cargo 消费者的字段失效。此测试未测进程内热更新及大列表投影开销。
