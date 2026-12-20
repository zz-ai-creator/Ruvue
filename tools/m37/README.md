# Rust component contracts / Rust 组件公开契约

Run `ruvue context tools/m38/Popups.rv --json` and inspect `components`. Paths identify imported source files, so two mounts of one component share one contract. Public inputs include type and requiredness. Events, slots, exposed fields, the native type information in `rustAbi` and original names in `rustNames` are available without executing the application. Do not publish the raw context when it contains private workspace paths.

运行 `python tools/check-rust-library.py target/debug/ruvue.exe --composition` 生成临时跨包工程。Panel 挂载两次，公开清单只保留一份。必需属性为 label，具名和默认插槽为 title、default，事件 changed 映射到 Rust 的 Changed，引用只能读取 total。私有 count 不出现在契约中。

The 30-step scenario checks caller-owned reactive slot content, fallback content, two independent instances, event counts, exposed snapshots and remount. It also checks caller and child group names and geometry. The caller's inline height wins over the child root height. An unknown slot must fail at the call site.

对照工具同时检查父级传入样式、无障碍名称、按钮位置、条件卸载时引用失效以及重挂后的状态。错误插槽应定位到调用方。公开契约描述源码接口，动态名称和布局仍需通过挂载或场景验证。
