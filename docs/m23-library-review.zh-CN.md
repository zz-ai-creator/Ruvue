# M23.3 Rust 组件库阶段复审

[两包测试](../tools/check-rust-library.py)从临时 Cargo workspace 开始构建。库用 `ruvue prepare` 生成 `ruvue-generated/views.rs`，在自己的 crate 根包含该文件。应用通过公开组件表和依赖别名解析组件。编译器按文件身份注册行为，声明方编译工厂，模板和 CSS 在应用侧组合。工厂标识包含包名、版本、相对路径及 Rust 脚本摘要。组件库需随包分发准备好的模块和组件源文件。应用不会改写依赖目录。

## 本轮结果

- `python tools/check-rust-library.py <cli>`。两主题 × 两倍率各 38 步通过。库内私有函数通过仅声明于库中的依赖读取特性控制的初值 41。消费方经 Cargo 别名与 Rust 导入别名使用同一组件，验证点击、两次受控拒绝、插槽声明方读值、嵌套 Dialog 正反 Tab、Escape 与按钮关闭回焦、卸载重挂载。实际宿主 Cargo 正常依赖树无 QuickJS、V8，测试返回 native 与 requiresVm=false。
- 编译包装器记录模板文字和 CSS 高度分别修改后编译单元与链接次数均为 0。生成模块和宿主文件哈希、修改时间保持一致。Rust 脚本增量从 1 改为 2 后显示 43，实测只有 real_kit 与消费宿主两个编译单元。
- 拒绝导入私有组件、静态表与 index.ts 重名、已有 views 模块。不同名静态导出可同时准备。检查 exports 中 Rust 导入建议与模型 ABI。
- 工作区 173 项通过、38 默认忽略。显式运行 native_task_scenarios 通过，工作区全目标严格 Clippy 通过。

## 边界

本次用本地路径库和原生离屏宿主验证。未据此宣称发布包、远端注册表、同版本多来源冲突或跨语言运行时通过。库需显式执行 prepare。编译器未包办任意 Cargo crate 根路径的冲突检查。M24 继续验证脚本适配和双向嵌套。
