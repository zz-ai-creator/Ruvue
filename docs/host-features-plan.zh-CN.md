# Ruvue 宿主与可选能力设计（提案）

目标是让应用按交付需求选择依赖。模板和 CSS 热更新沿用已有宿主能力，不能因页面内容变化自动切换 Cargo 特性。默认兼容已有应用。本文新增的配置名均为提案。

## 两层选择

1. 宿主由入口决定。纯离线检查、测试或渲染且无需桌面导入时使用 UI。运行窗口、预览或依赖桌面桥接时使用 Desktop。Desktop 包含 UI。离线入口若需桌面桥接，应在构建报告解释升级原因。显式限定 UI 时报告冲突。
2. 应用选择 full 或 lean 预设。full 沿用现状。lean 保留文本、布局、绘制、SVG 和 PNG，桌面另保留窗口、无障碍、文字及文件剪贴板。额外图片解码和系统图片剪贴板分别按需加入。不能把 lean 解释成完全无图片支持。

| 宿主 | full | lean | 可叠加的 Ruvis 特性 |
|---|---|---|---|
| UI | ui | ui-svg | image-codecs |
| Desktop | desktop | desktop-svg | image-codecs、clipboard-image |

表中精简特性以 Ruvis 本地 a3c5dcc 为准。image-codecs 当前整组提供 JPEG/WebP，未验证单格式拆分。clipboard-image 可能间接引入 image，必须核对实际特性。原有 gles、texture-d3d11、complex-scripts、webgl2 等仍可能传递开启完整版。首轮只开放软件路径，其他组合待依赖解耦或实测后放行。脚本引擎、网络取图、静态 UI、CRT 及体积优化与上述选择分别处理。

## 配置与依赖归属

建议应用入口在 Cargo.toml 中声明一次，CLI 与 ruvue-build 共用解析器。单文件可用提议的 --media-profile lean 临时选择。已有工程显式配置与 CLI 冲突时报告两处来源。没有配置时沿用 full。

~~~toml
[package.metadata.ruvue.runtime]
media-profile = "lean"
media-features = ["image-codecs"]
~~~

Cargo metadata 不会设置依赖特性。直接使用 ruvue 的应用还须显式选择 facade 特性。当前 default-features=false 仍强制 desktop，不能仅靠关闭默认特性瘦身。建议 facade 保留原有无参数桌面行为，另提供显式 desktop-svg 档。若 Cargo 无法在同一依赖边兼顾旧版和新版，采用单独的精简入口包共享宿主实现，避免把互斥行为编码成负向特性。纯 UI 入口必须先隔离依赖 desktop::Wake 的 Context、prepared! 和窗口桥接。默认包与旧注册表组合单独回归。未提供新版特性的 Ruvis 不得接收未知 feature。

## 解析与验收

- 构建前按目标平台、实际 Cargo 参数和准确的 Ruvis 包 ID 核对声明和解析结果。跟踪应用、组件、生成宿主和驱动的特性合并。显式 lean 遇到 ui、desktop 或未请求能力时给出依赖链和修复建议，阻止无提示扩包。缺失能力报出所需特性，不静默跳过资源。
- 构建报告区分请求、实际启用和来源。缓存键包含宿主、规范化特性、依赖来源与目标。换能力须重建，改模板、CSS 或脚本内容不自动扩包。动态资源按运行时可用能力诊断。
- 第一阶段验证离线和软件桌面底座、旧默认及反向依赖树。第二阶段接入 facade、CLI、prepare 和构建报告，覆盖旧依赖、冲突和缓存互切。第三阶段验证 SVG/PNG、JPEG/WebP、剪贴板与可选渲染器组合，比较同源 Release 体积、启动和实际渲染，分别报告成功与拒绝用例。

## 隔离联验证据

Ruvue a42f7c2 归档搭配 Ruvis a3c5dcc，本地 target/lean-a3c5 仅在归档内替换生成清单的特性及 facade 依赖。Windows、独立空宿主缓存、原 examples/counter/Rust.rv。离线 ui-svg 通过 smoke.json 7 步，rust-view、requiresVm=false。桌面 desktop-svg 成功构建，实测 Counter 窗口创建、正常关闭、退出码 0。两个生成清单的 cargo tree --locked -e features 均含 resvg，桌面含 arboard，均未引入 image、moxcms。examples/rust-app 的精简 facade 仅检查依赖树。记录见 test.log、desktop.log、两份 .tree 和 facade.txt。未验证图片解码、剪贴板读写、GPU、体积收益或正式 CLI 选项。主工作树未切换依赖。
