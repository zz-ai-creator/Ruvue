# 多行编辑器联合验收

在 Ruvue 仓库根目录执行。需要 Python 3.12、Pillow、Rust 和本地提交 `58ae430`。
以下路径为全新测试目录。两个 CLI 使用同一份 Ruvue 归档，仅在第二份的多行编辑器挂载后调用 `set_editor_window`。
Ruvis 路径应指向指定版本的干净归档。

```powershell
$env:RUVUE_DEV_ROOT="$PWD"
$env:RUVUE_CACHE_DIR="$PWD/target/editor-cache"
$env:RUVIS_PATH="$PWD/target/eccec2f"
$env:EDITOR_TIMED="1"
Remove-Item Env:EDITOR_WINDOW -ErrorAction Ignore
python tools/css-compat/editor_stage.py target/full-source
python tools/css-compat/editor_stage.py target/window-source --window
python tools/css-compat/editor_long.py target/full-source/target/debug/ruvue.exe target/full 1000 10000
$env:EDITOR_WINDOW="1"
python tools/css-compat/editor_long.py target/window-source/target/debug/ruvue.exe target/window 1000 10000 100000
python tools/css-compat/editor_compare.py target/full target/window 1000 10000
python tools/css-compat/editor_caret.py target/caret target/full-source/target/debug/ruvue.exe target/window-source/target/debug/ruvue.exe
```

如已指定 CARGO_TARGET_DIR，请分别保存两个 CLI，避免后一次构建覆盖前一次。
每轮生成两个独立宿主，要求每步通过，并比较文末、文首、返回文末的完整 RGB。
文首和文末通过全选后向左、向右折叠选区定位，覆盖光标驱动的滚动，不测滚轮。
IME 使用场景命令，未调用操作系统输入法。预编辑期间已提交值保持不变。

计时覆盖生成宿主 app.step，单位微秒，包含该步触发的模型同步和布局。
测量结束后才写入步号和耗时。编译、进程启动和载入场景均不计入。
重复给出行数可追加样本，比较脚本输出每步中位数并核对最后一轮图片。
步号从 0 开始。1 为整段输入，4 为反向跨行选择，7 为预编辑，10 为取消，
14 为提交，16 为撤销，18 为重做，21 和 24 为返回文首和文末。
使用独立输出目录区分版本，首次失败应保留原图和日志。

## Windows 软件宿主联验

Ruvis `eccec2f`，Ruvue `58ae430`，静态 Release 三轮中位数，单位毫秒。存在并行编译，数据只用于本机对照。

| 行数与模式 | 整段输入 | 跨行选区 | 预编辑 | 撤销 | 返回文末 |
|---|---:|---:|---:|---:|---:|
| 1,000 完整 | 14.910 | 13.675 | 12.951 | 12.724 | 11.066 |
| 1,000 窗口 | 1.740 | 0.319 | 0.277 | 0.458 | 0.235 |
| 10,000 完整 | 110.825 | 112.242 | 111.170 | 119.480 | 121.294 |
| 10,000 窗口 | 4.134 | 0.409 | 0.228 | 1.481 | 0.225 |
| 100,000 窗口 | 12.559 | 0.613 | 0.485 | 8.084 | 0.361 |

每组双宿主三轮各 27 步通过。前两种规模完整与窗口模式共 12 帧 RGB 一致。
十万行只验窗口模式。额外 1,000 行 9 帧覆盖选区、预编辑、提交、撤销和同排光标往返，四条路径一致。
原 `0320355` 完整与 `dddddcd` 窗口模式在万行的文末、文首和返回分别差 3769、3561、3899 像素。
同版 `dddddcd` 完整模式与旧基线一致。Ruvis 自 `dc4c657` 起对离屏字形提前裁剪，保留原采样上限，完整与窗口模式恢复一致。
