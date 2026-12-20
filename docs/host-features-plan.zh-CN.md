# Ruvue 宿主与可选能力设计（提案）

目标是让应用按交付需求选择依赖。模板和 CSS 热更新沿用已有宿主能力，不能因页面内容变化自动切换 Cargo 特性。默认兼容已有应用。本文新增的配置名均为提案。

## 两层选择

1. 宿主由入口决定。纯离线检查、测试或渲染且无需桌面导入时使用 UI。运行窗口、预览或依赖桌面桥接时使用 Desktop。Desktop 包含 UI。离线入口若需桌面桥接，应在构建报告解释升级原因。显式限定 UI 时报告冲突。
2. 按功能声明能力。full 保留旧入口，精简组合只是推荐起点，各能力可单独选配。仅在明确选择时关闭无障碍，去除无障碍的实验组只用于测量。clipboard-files 隐含 clipboard。

| 宿主 | 默认完整特性 | 精简组合 | 独立对照 |
|---|---|---|---|
| UI | ui | ui-core、svg、png | 去掉 png |
| Desktop | desktop | window、svg、png、clipboard-files、accessibility | 单独去掉 png 或 accessibility |

功能名以 Ruvis 新候选清单为准。旧预演使用的 ui-svg 和 desktop-svg 不作为正式入口。其他格式、图片剪贴板及 GPU 组合先检查候选清单和实际依赖树。脚本引擎、网络取图、静态 UI、CRT 及体积优化分别处理。

## 配置与依赖归属

建议应用入口在 Cargo.toml 中声明一次，CLI 与 ruvue-build 共用解析器。单文件可用提议的 --host-features 指定功能列表。已有工程显式配置与 CLI 冲突时报告两处来源。没有配置时沿用 full。

~~~toml
[package.metadata.ruvue.runtime]
host-features = ["window", "svg", "png", "clipboard-files", "accessibility"]
~~~

Cargo metadata 不会设置依赖特性。直接使用 ruvue 的应用还须显式选择 facade 特性。当前 default-features=false 仍强制 desktop，不能仅靠关闭默认特性瘦身。建议 facade 保留原有无参数桌面行为，另提供逐项特性转发。若 Cargo 无法在同一依赖边兼顾旧版和新版，采用单独的精简入口包共享宿主实现，避免把互斥行为编码成负向特性。纯 UI 入口必须先隔离依赖 desktop::Wake 的 Context、prepared! 和窗口桥接。默认包与旧注册表组合单独回归。未提供新版特性的 Ruvis 不得接收未知 feature。

## 解析与验收

- 构建前按目标平台、实际 Cargo 参数和准确的 Ruvis 包 ID 核对声明和解析结果。跟踪应用、组件、生成宿主和驱动的特性合并。显式精简组合 遇到 ui、desktop 或未请求能力时给出依赖链和修复建议，阻止无提示扩包。缺失能力报出所需特性，不静默跳过资源。
- 构建报告区分请求、实际启用和来源。缓存键包含宿主、规范化特性、依赖来源与目标。换能力须重建，改模板、CSS 或脚本内容不自动扩包。动态资源按运行时可用能力诊断。
- 第一阶段验证离线和软件桌面底座、旧默认及反向依赖树。第二阶段接入 facade、CLI、prepare 和构建报告，覆盖旧依赖、冲突和缓存互切。第三阶段验证 SVG/PNG、JPEG/WebP、剪贴板与可选渲染器组合，比较同源 Release 体积、启动和实际渲染，分别报告成功与拒绝用例。

## 同参数体积联验

固定同一 Ruvis 提交、工具链、Windows x64 MSVC 目标、Cargo release 默认优化与 CRT。分别冻结离屏及桌面 Counter 的生成源码，各组只改 Ruvis 特性，保存锁、特性树、构建日志及可执行文件。比较同一宿主内相对 full 的 EXE 字节差和百分比，另列 RVUI 文件大小。去除单项时以对应精简组合为基线。构建失败单列，不沿用旧产物。离屏重跑七步场景，桌面核验窗口创建及关闭。功能缺失时应明确拒绝，不能将成功链接当作功能通过。

## 历史隔离联验证据（已替代）

Ruvue a42f7c2 归档搭配 Ruvis a3c5dcc，本地 target/lean-a3c5 仅在归档内替换生成清单的特性及 facade 依赖。Windows、独立空宿主缓存、原 examples/counter/Rust.rv。离线 ui-svg 通过 smoke.json 7 步，rust-view、requiresVm=false。桌面 desktop-svg 成功构建，实测 Counter 窗口创建、正常关闭、退出码 0。两个生成清单的 cargo tree --locked -e features 均含 resvg，桌面含 arboard，均未引入 image、moxcms。examples/rust-app 的精简 facade 仅检查依赖树。记录见 test.log、desktop.log、两份 .tree 和 facade.txt。未验证图片解码、剪贴板读写、GPU、体积收益或正式 CLI 选项。主工作树未切换依赖。
