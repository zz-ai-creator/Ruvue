# Windows 静态 CRT 与 RV-Explorer M1

在 Windows x64 MSVC 使用 Ruvis 0.2.2、软件渲染和同一份 Rust 视图。默认组沿用 Cargo 动态 CRT。静态 CRT 组仅增加 `--static-crt`。原生 UI 直接编译进程序，动态 UI 需要同名 RVUI v2。两种 UI 均可搭配两种 CRT。使用 `--size` 时仍采用 panic abort，不能通过栈展开恢复。CRT 选项本身不改变 panic 策略。

## 结果

每组启动一次预热，再轮换顺序各启动 16 次。表中时间为中位数 / P90，单位 ms。窗口可见取外部首次观察到窗口可见的时间，首帧取应用首次提交时间，两者均从启动进程开始。整包仅含应用 EXE 和需要的 RVUI。[原始测量 CSV](static-crt-m1.csv) 中第 0 轮为预热，末尾 default 和 static 分别表示默认和静态 CRT。

|配置|UI|CRT|EXE 字节|整包 MiB|可见 ms|首帧 ms|直接 DLL 数|
|---|---|---|---:|---:|---:|---:|---:|
|release|原生|默认|9,227,776|8.800|33.83 / 35.31|72.01 / 82.45|25|
|release|原生|静态|9,409,024|8.973|33.21 / 38.23|68.99 / 82.63|18|
|release|RVUI|默认|11,073,536|10.575|34.82 / 39.12|73.15 / 78.66|25|
|release|RVUI|静态|11,254,272|10.747|34.02 / 38.46|71.75 / 86.01|18|
|size|原生|默认|5,181,952|4.942|33.99 / 46.47|71.81 / 85.19|25|
|size|原生|静态|5,351,424|5.104|32.89 / 33.33|67.20 / 71.28|18|
|size|RVUI|默认|5,992,960|5.729|34.82 / 39.94|73.90 / 88.98|25|
|size|RVUI|静态|6,163,968|5.893|35.11 / 43.36|72.46 / 87.04|18|

启用静态 CRT 后，默认 Release 的两种宿主分别增加 177 和 176.5 KiB，体积优先的两种宿主分别增加 165.5 和 167 KiB。本次首帧中位数降低 1.40 至 4.61 ms，P90 有升有降。样本不足以保证启动提速。需要减少对机器上 VC 运行库的依赖时可选择静态 CRT，已有运行库且重视包体时可沿用默认配置。

## DLL 依赖与分发

用 MSVC dumpbin /dependents 检查，直接导入名称忽略大小写并去重。四组配对均从 25 个降至 18 个。静态 CRT 删除了 VCRUNTIME140.dll 以及 heap、locale、math、runtime、stdio、string 六个 api-ms-win-crt-…-l1-1-0.dll 接口集，没有新增直接导入。接口集是 Windows 的逻辑名称，不能据此推算需要随包分发的文件数。

另起每个进程，等待输入空闲后再等 400 ms，确认存在主窗口并枚举模块。排除应用本身，默认 CRT 组各有 52 个模块，静态 CRT 组各有 51 个，差集仅为 VCRUNTIME140.dll。两组均加载了 Windows 的 ucrtbase.dll、msvcrt.dll 和 msvcp_win.dll。此结论仅覆盖本机 M1 启动路径，第三方 DLL 以及后续按需加载的模块需单独检查。

## 兼容性

8 个构建都是 GUI 子系统，宿主缓存键各不相同，切回默认 CRT 可复用此前缓存。4 个原生宿主无需外置视图，4 个动态宿主的配套文件均为 14,827 字节的 RVUI v2，逐字节相同。动态宿主使用标准输入读取截断文件时均返回退出码 2。

真实窗口中用 Tab、Enter 切换主题。初次截图的差异限于按钮焦点框，再按 Tab 后差异移动到下一按钮。统一点击页面空白处清除焦点后，8 个构建的初始截图和切换后的截图分别逐像素一致。

## 复测

使用安装了 Windows MSVC、Rust 和 Python 的 x64 开发者终端，确认 dumpbin 在 PATH 上。先在本仓库运行 `cargo build --locked -p ruvue-cli`。本次 M1 的 App.rv、CSS、场景与 RV-Explorer 一致，隔离副本使用当前检出的 Ruvue 依赖，使用 CLI 生成入口。在 PowerShell 中将 $project 设为 M1 项目目录，执行以下命令。

```powershell
$cli = (Resolve-Path target/debug/ruvue.exe).Path
$native = ./tools/check-crt.ps1 -Cli $cli -Project $project
$dynamic = ./tools/check-crt.ps1 -Cli $cli -Project $project -DynamicView
$dir = New-Item -ItemType Directory -Force target/crt-comparison
$files = foreach ($row in ($native + $dynamic)) {
    $ui = if ($row.ViewBytes) { 'rvui' } else { 'native' }
    $name = "$($row.Profile.TrimStart('-'))-$ui-$($row.CRT)"
    $exe = Join-Path $dir.FullName "$name.exe"
    Copy-Item -LiteralPath $row.Executable -Destination $exe
    if ($row.ViewBytes) {
        Copy-Item -LiteralPath ([IO.Path]::ChangeExtension($row.Executable, 'rvui')) -Destination (Join-Path $dir.FullName "$name.rvui")
    }
    dumpbin /nologo /dependents $exe | Set-Content (Join-Path $dir.FullName "$name.txt")
    $exe
}
$files = $files | Sort-Object
python tools/bench-startup.py @files --output (Join-Path $dir.FullName 'results.json')
```

[CRT 检查脚本](../tools/check-crt.ps1) 要求环境默认使用动态 CRT。它会确认切回默认配置能命中原缓存，检查窗口和首帧，并对动态视图检查头部和内容一致性。[启动脚本](../tools/bench-startup.py) 按 RV Explorer 窗口标题及进程 ID 识别样本。耗时为本机预热测量，不能代表冷启动或其他硬件。
