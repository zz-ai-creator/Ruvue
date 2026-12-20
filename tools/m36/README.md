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

## Keyed updates / 稳定键更新

~~~sh
cargo test --locked -p ruvue-runtime --test native_transactions
cargo test --locked -p ruvue-runtime --test native_transactions hundred_thousand_row_reorder -- --ignored
~~~

The second test publishes 20 batches of 5,000 items after two seed rows. It exercises both full-array and delta hosts. Each batch evaluates only the new rows. Reversing all 100,002 keys updates the click index to 100,001 and reuses every rendered row when no rendered expression depends on the index. An index used by a template invalidates its dependent rows.

Profiling counts insertedRows, removedRows and movedRows per projection, including intermediate settlements. A move counts a surviving key with a changed ordinal in its parent. reusedRows counts skipped cell evaluations. Input vector reads, key lookup and order tracking still scan the source on a list change. This worker test excludes native layout, painting and process memory.

第二项测试从两行开始，依次提交 20 批，每批 5,000 行，覆盖完整数组和增量发布。每批只计算新增行的显示列。模板不依赖索引时，逆序 100,002 个键后复用全部行的显示内容，点击读取的新索引为 100,001。显示索引时相应行会重新计算。

分析计数覆盖每次投影，包括中间更新。movedRows 统计同一父级下序号改变的存续键。reusedRows 表示跳过显示列计算的行数。列表变化时仍会读取源向量、检查键并跟踪顺序。工作线程测试未包含布局、绘制和进程内存。
