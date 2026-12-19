# 构建并验证任务列表

[English](workflow.md) · [文档](../README.zh-CN.md)

使用[当前版本编译的 CLI](start.zh-CN.md)，从仓库根目录执行。把[父组件](../../examples/rust-tasks/App.rv)与[编辑器](../../examples/rust-tasks/Entry.rv)放在同一目录。先跑原生引擎。

```sh
ruvue check examples/rust-tasks/App.rv --json
ruvue test examples/rust-tasks/App.rv --engine native --scenario examples/rust-tasks/test.json --json
ruvue run examples/rust-tasks/App.rv --watch
```

1. Tab 到 Tasks，输入 Alpha。提交前就能看到草稿。对照[组件实操](components.zh-CN.md)查看回写。
2. 添加 Alpha 和 Bravo，按 Reverse。Bravo 到首行。点 Finish Alpha 验证重排后动作仍跟随任务 ID。删除两行检查空分支。
3. watch 期间修改 Entry 的 gap，保持行 ID 不变，验证草稿仍在。脚本改动参阅[热更新规则](reload.zh-CN.md)。
4. 关闭窗口。以下前六步可以另存为独立场景。完整回归使用 [21 步文件](../../examples/rust-tasks/test.json)。

```json
[
  {
    "assertVisible": "Tasks (0)"
  },
  {
    "key": "Tab"
  },
  {
    "assertFocused": "Tasks"
  },
  {
    "type": "Alpha"
  },
  {
    "assertVisible": "Draft Alpha"
  },
  {
    "click": "Add"
  }
]
```

## 诊断失败的修改

复制 [Rust 计数器](../../examples/counter/Rust.rv)，把开关的 `v-model="enabled"` 改为 `v-model="summary"`。检查应返回 `RV9001` 和 `v-model requires a writable Bool field: summary`。该 getter 返回显示文本。恢复布尔字段，单独核对派生文字。下面的命令在临时副本上验证修复，同时测试每次加三和显示翻倍。

```sh
python tools/m31_trials.py target/debug/ruvue
```

Windows 传入 `target/debug/ruvue.exe`。若场景尚未执行就失败，先检查路径和原生工具链。若保存后界面没有变化，先查看 watch 诊断再决定是否重启。
