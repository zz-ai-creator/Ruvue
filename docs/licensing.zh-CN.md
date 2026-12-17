# 许可与分发

[English](licensing.md) · 简体中文

以[完整英文许可](../LICENSE)为准。RAL-1.0 是公开源码的自定义许可简称。Cargo 使用 `license-file` 指向全文，不宣称拥有 SPDX 标识或 OSI 认证。

## 适用范围

- [ruvue 0.1.0-alpha.1](https://crates.io/crates/ruvue/0.1.0-alpha.1)、[早期源码](https://github.com/zz-ai-creator/Ruvue/tree/525e0228768ca464bba669aaf339b6f62247f5ed)及其他已按 MIT 授权的副本保留[原有许可](../licenses/MIT-legacy.txt)。旧授权不追加标签义务。解析器延续了早期代码，保留相应声明。
- RAL 仅适用于有权授权的权利人明确按本许可提供的版本及部分。不能单凭版本号判断。保留已有声明，向贡献者取得授权或继续按其原有且兼容的条款使用。
- 对于项目有权授予的部分，允许免费使用、修改、再分发、收费销售和闭源商用。免版税，无需采用 GPLv3 或公开自有源码。

## GUI 对外分发

使用受本许可覆盖的项目实现、生成或运行界面的 GUI 软件，即使不随应用提供构建工具，对外分发时也须署名。商业、非商业、开源、闭源均适用，包括向客户交付、提供下载及向用户交付网页界面。个人学习、内部开发和测试未对外分发时免展示。仅运行软件的用户无需操作。

| 适用项目 | 展示文本 |
|---|---|
| Ruvue | `#Ruvue` |
| Rufluent | `#Rufluent` |
| 两者 | `#Ruvue #Rufluent` |

在关于页、启动画面、设置、技术致谢、应用官网或公开下载页任选一处清晰展示，确保容易找到。无需常驻水印。向下游分发者传递并要求保留署名义务。纯非 GUI 工具免展示；再分发受许可部分时仍须保留法律声明。

## 代码及打包边界

| 内容 | 分发检查 |
|---|---|
| 自有应用、数据和设计 | 自行选择许可。编译输入不会转移所有权。 |
| 生成的 Slint 和其他输出 | 单独识别复制的受许可代码。即使完全没有复制 Ruvue 代码，对外分发受覆盖 GUI 时仍须展示标签。 |
| 复制的示例、Rust 宿主、JS 引导代码和链接的运行时 | 保留适用的版权及完整许可。二进制附带便于查阅的法律声明。 |
| CLI、编译器和开发套件 | 分发前核查 API 暴露及授权范围，闭源也要核查。 |
| Slint 生成的 Rust、控件、字体、随附库和引擎二进制 | 按实际交付内容逐项核查上游条款。RAL 不授予这些第三方权利。 |

`ruvue new`、桌面构建和预览会在生成目录附带 `LICENSE-Ruvue.txt`、`MIT-legacy-Ruvue.txt` 和 `ATTRIBUTION-Ruvue.txt`。复制产物时应随附适用的声明。CLI 不指定应用自身的许可，不在界面强制植入标签，也不自动生成完整的第三方声明清单。单独使用 `emit` 只输出源代码。分发者应另行准备法律声明和可见署名。

## Slint 和其他依赖

锁定的 Slint 1.19.1 相关包列出 GPL-3.0-only、[Slint Royalty-free 2.0](https://github.com/slint-ui/slint/blob/v1.19.1/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md) 和 [Slint Software 3.0](https://github.com/slint-ui/slint/blob/v1.19.1/LICENSES/LicenseRef-Slint-Software-3.0.md) 等选项。应核查实际版本、用途及签署的协议。免版税选项另有署名方式，不覆盖嵌入式系统。RAL 标签不能替代这些义务。

上述两项 Slint 非 GPL 条款均对暴露 Slint 部分或全部 API 的应用分发设有限制。Ruvue 的编译器内部类型不公开，但注册表和 CLI 提供控件元数据、签名查询和 Slint 代码生成，生成宿主还会编译 Slint。分发具有这些接口的框架、SDK、编译器或宿主二进制前，应向权利人确认具体范围。若选择 GPL 路径，还需单独评估兼容性。

按目标平台及功能组合核查直接和传递依赖、嵌入资源与预编译二进制。为实际交付的 QuickJS、rquickjs、V8、Rust 绑定及其他组件附带适用的许可和声明。封装库的许可不能代表全部底层原生依赖。
