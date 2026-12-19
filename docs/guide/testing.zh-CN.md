# 输入与无障碍

[English](testing.md) · [文档](../README.zh-CN.md)

```sh
ruvue test examples/hello-world/Rust.rv --scenario examples/hello-world/smoke.json --json
ruvue test examples/rust-tasks/App.rv --scenario examples/rust-tasks/test.json --json
```

第一组聚焦 Project name，替换选中文字并验证 Reset。第二组检查 Tab、输入、添加、重排与删除。标签与编辑器重名时，查询同时指定角色。用 `assertFocused` 检查键盘顺序，用 `assertSemantics` 验证提交值和无障碍状态。

虚拟计时器使用 `advanceMs`，等待后台任务使用 `awaitTasks`。复现[任务截图](../media/tasks.png)时，把第二条命令中的场景替换为 `examples/rust-tasks/showcase.json`，工作目录会生成 `tasks.png`。[场景协议](../automation.zh-CN.md) · [讲述人听测](../m26-reader.zh-CN.md)。角色断言不能单独证明实际播报。
