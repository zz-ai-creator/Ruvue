# 可选宿主功能与体积实测

本地实现，尚未发布。新配置依赖支持细分特性的 Ruvis，本次核验 `a47a5d889c5fbc7c65c2d86c25dbfb1e9a996e4c`。未配置时生成清单仍使用原来的 `ui` 或 `desktop`，可继续用 crates.io 的 Ruvis 0.2.2 和原有 ruvue 依赖。请勿将候选的同名版本号当作功能依据。

## CLI

在仓库根执行，路径指向支持细分特性的 Ruvis 检出目录。交付桌面应用建议保留 accessibility。

~~~powershell
$renderer = "../Ruvis/target/p12"
ruvue build examples/counter/Rust.rv --release --ruvis-path $renderer --host-features "window,svg,png,clipboard-files,accessibility" --json
ruvue test examples/counter/Rust.rv --scenario examples/counter/smoke.json --ruvis-path $renderer --host-features "ui-core,svg,png" --json
~~~

| 功能 | 启用方式及边界 |
|---|---|
| 基础界面 | ui-core 包含布局、文本和绘制。window 包含 ui-core 和桌面窗口 |
| 图片 | svg、png、jpeg、webp 可分别开启。内联 SVG 需要 svg，render 导出需要 png。动态 img 的解码失败走 error 路径 |
| 剪贴板 | clipboard 支持文字。clipboard-files 和 clipboard-image 各自包含 clipboard。图片剪贴板是底层能力，不增加脚本方法 |
| 系统无障碍 | accessibility 启用平台适配。关闭后场景语义仍在，系统读屏无法使用该树 |

`--host-features` 接受逗号列表。显式列表开启软件宿主选择，空列表及未知名字报错。build、run、preview 需要窗口。常规 check、test、tree、render 选择 ui-core 并剔除桌面项，原生导入要求桌面时沿用桌面路径。显式仅选 ui-core 的配置不能用于桌面。暂不与 gles、纹理或 complex-scripts 组合。保留原完整配置可用这些功能。

生成清单关闭 Ruvis 默认特性。CLI 校验本地清单和 Cargo 实际产物，JSON 的 toolchain.host.hostFeatures 为入口筛选后的选择，packages 中 ruvis 的 features 为实际启用项。若依赖额外打开完整包或未请求功能，使用 `cargo tree -e features -i ruvis` 定位来源。相同列表的重排和重复项共用缓存。改变有效功能集合会更换宿主。模板、CSS 和脚本的内容变化不会自动增加能力，热更新仍受原有契约限制。

## Cargo 应用

单文件可以只用命令行。项目可在 Cargo.toml 声明下列配置。元数据与命令行均提供时，两份列表规范化后必须相同。元数据不会自动修改 Cargo 依赖。

~~~toml
[package.metadata.ruvue]
entry = "src/Counter.rv"

[package.metadata.ruvue.runtime]
engine = "native"
host-features = ["window", "svg", "png", "clipboard-files", "accessibility"]

[dependencies]
ruvis = { path = "../Ruvis/crates/ruvis", default-features = false, features = ["window", "svg", "png", "clipboard-files", "accessibility"] }
ruvue-runtime = { path = "../Ruvue/crates/ruvue-runtime" }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
~~~

替换相对路径并保留业务依赖。精简 Cargo 应用直接依赖上述包。旧 ruvue 门面即使设置 default-features=false 也会启用完整 desktop，因此保留原项目时无需迁移，选择精简时才更换入口。将 src/main.rs 的 `ruvue::prepared!();` 改为下列写法，保留自己的 main 逻辑。

~~~rust
include!("../target/ruvue/app.rs");

fn main() {
    run();
}
~~~

将 RUVIS_PATH 指向同一检出目录，再执行 `ruvue prepare` 和 `cargo check`。prepare 会验证当前平台 Cargo 解析出的直接 ruvis 依赖，支持动态及 --release 静态入口。仅调用 build.rs 时应用需自行核验 Cargo 特性合并。依赖旧门面重导出 API 的代码需要同步调整导入。本轮未验证跨目标构建、系统图片剪贴板读写或其他操作系统。

## Windows x64 实测

Ruvue Rust Counter，rustc 1.100.1，x86_64-pc-windows-msvc，Cargo 默认 release，动态 CRT。通过 CLI 生成两套可重用宿主，分别冻结 main.rs 后以相同参数构建。离屏源码 SHA256 前缀 100edbf1e976，桌面 3fbef1f90e44。每个系列只换 Ruvis 特性。桌面另有完全相同的 30,204 字节 RVUI 文件。这里比较 EXE，不能直接外推到静态 UI、体积优化档、安装包或其他应用。

| 组合 | EXE 字节 | 相对本组完整配置减少 |
|---|---:|---:|
| 离屏 ui | 11,495,424 | — |
| 离屏 ui-core、svg、png | 10,550,784 | 8.22% |
| 离屏精简去 png | 10,542,080 | 8.29% |
| 桌面 desktop | 14,203,904 | — |
| 桌面 window、svg、png、clipboard-files、accessibility | 13,103,104 | 7.75% |
| 桌面精简去 png | 12,914,688 | 9.08% |
| 桌面精简去 accessibility | 12,593,152 | 11.34% |

三组离屏各过 7 步。完整与精简 PNG 字节相同，关闭 png 后拒绝保存。离屏工具自身的基准图比较依赖 tiny-skia/png-format，故关闭 Ruvis 的 png 不会删除所有 PNG 代码。四组桌面均能创建并正常关闭。三组提供无障碍的窗口均通过 UI Automation 调用 Increment，读到 Value: 1。关闭适配时未找到 Increment，509,952 字节的节省伴随实际功能损失，不推荐作为默认值。

独立动态图片实验使用相对路径加载 SVG、JPEG、PNG 和 WebP。只选 ui-core 全部报告 Failed，选 svg、png 仅对应两项 Loaded，开启四种格式后全部 Loaded。初次用错误的 @assets 路径未将资源纳入表中，该次不用于判定格式能力。

另测普通 CLI 静态 Rust Release 五项组合及注册表默认桌面，两者均经 UI Automation 读到更新并正常退出。原版图片示例 5 步通过，QuickJS 和 V8 的 TypeScript Counter 各 7 步通过。七组数据只统计纯 Rust，使用联验时工作树生成的源码，包含尚未提交的视口调度改动。初版候选在联编中发生变更，其数据未纳入表格。

## 复测

先以同一空缓存分别运行上文的 test 和 build，生成用于体积测量的桌面宿主时**去掉 --release**，保留动态视图。取两份 JSON 的 executable 父目录作为下列参数。脚本随后统一执行 Cargo release，要求 Ruvis 工作树干净。输出目录须为新目录。

~~~powershell
python tools/host-size.py --ui $uiDir --desktop $desktopDir --renderer $renderer --out target/host-comparison
python tools/host-size-check.py target/host-comparison --cli target/debug/ruvue.exe
~~~

第二条命令需要 Windows、PowerShell 7 和 UI Automation。检查 report.json、各目录的 Cargo.lock、features.txt、build.log、测试日志和 window.json。此次测量原始文件在本地 target/host-matrix/final。历史 desktop-svg 和 ui-svg 只用于早期预演，已由按功能组合取代。
