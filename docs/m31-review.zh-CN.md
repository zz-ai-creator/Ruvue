# M31 文档工程复审

以 [M31 计划](m31.zh-CN.md)和提交 `3559e16` 为起点。在独立工作树执行，未计入并行开发中的 CSS 改动。工具使用同一版本的 CLI 和本地匹配的 Ruvis。当前写法以[指南](README.zh-CN.md)、能力快照和实际运行结果为准。

## 交付与边界

| 范围 | 结果 |
|---|---|
| 0～1 | 文档索引说明版本优先级。模板指南对照 Rust 和 TS，逐项覆盖 Rust 十个指令。模型负例检查 RV9001 和具体消息。 |
| 2～3 | 组件页引用实际 Entry 源码，任务列表验证添加、重排、完成与删除。补充模型拒绝、销毁、TS、JS、混合和重启规则。此次未重做长会话和跨引擎热更新性能测试。 |
| 4 | 38 个标签与 CLI 对照。102 个 CSS 单项样本中接受 84、警告 2、拒绝 16。查询支持按标签与属性过滤。样式生效和整帧一致需分开核验。 |
| 5 | 原生绘图说明引用真实 Rust 脚本。旧场景第 12 步 RV9401，顶层 Tab 越界先清焦。保留下一次 Tab 返回 Swap 的断言，补测失焦后，软件 1× 和 2× 共 96 个像素裁区与 12 项动画宽度通过。本轮未运行 GLES 实窗或外部纹理核验。 |
| 6～7 | 任务列表教程包含六步场景和完整回归入口。工具按引擎区分 Rust、通用指令清单和混合适配器。查询结果与 CLI 和样式样本对照。 |
| 8 | 扩大到 Git 收录的包、工具和示例 Markdown，核查本地链接、六对指南的代码块、组件源码、解析器文档测试和场景。11 个示例目录共 29 次运行、173 步。外部链接、全部语言等价性和所有片段的独立编译尚未全覆盖。 |
| 9 | 无历史 AI 仅查阅 Rust 计数器和中文模板页，首次提出 `saturating_add(3)` 并预测 `Value: 12`。首次检查与七步原生行为通过，零修复。按用户选择，人工场改为自动执行，未计作真人测试。另注入错误绑定，检查失败后恢复成功。单题不代表所有开发任务。 |

## 复跑

在仓库根目录构建 CLI，使用匹配的依赖。Windows 命令如下，图形输出使用新目录。

```sh
python tools/docs.py target/debug/ruvue.exe --check --smoke
python tools/m31_trials.py target/debug/ruvue.exe
python tools/check-rust-graphics.py target/debug/ruvue.exe target/m31-graphics-review
cargo test --locked -p ruvue-parser
cargo doc --locked --no-deps -p ruvue-parser
```

解析器参考已将过期的单个 style 改为 styles 列表，说明嵌套模板与 Rust 字符串中的结束标签。crate 单测 4 项、文档测试 2 项，严格 rustdoc 无缺失文档告警。只发布独立解析器。完整框架仍从源码构建。