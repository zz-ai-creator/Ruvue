# M29.0～M29.2 Rust-first 架构复审

[实施计划](m29-declarative.zh-CN.md) · [基线与版本](m29-coverage.zh-CN.md) · [CSS 问题记录](css-compat-issues.zh-CN.md)

本轮止于 M29.2。范围内的 Rust 路径可用，保留下面列出的能力边界。验收环境为 Windows，锁定 Ruvis `d0f28da`，未切换到 CSS UI 工作树，未恢复 Rufluent 联调。

## 分层与决策

- M29.0 `c7bbde8` 从锁定源码生成声明索引，标出脚本入口不一致及底层缺口。源码中的公开声明可能受平台和 feature 限制，不按声明数计算实现比例。
- M29.1 `b88fb7e` 将 element 清单放入编译器。CLI 的 list、inspect、capabilities、context 使用同一清单。注册数由 29 变为 38。CLI 契约正文仍由工具维护，后端继续负责实际支持范围与诊断，注册成功不能替代实跑。
- Rust 的 progress 复用既有 progressbar 角色、范围和样式。静态 select 共用选项校验、显示文字、弹层和选项结构。Rust 以视图计划持有值、标签与禁用表，通过类型化操作更新实例。选择提交后才执行 change，值未变时不重复通知。TS/JS 保留已有脚本处理器。两种实现的键盘策略仍有并行维护成本，保留共同场景。
- 新的选择指令令开发 IR 版本从 29 变为 30，旧开发宿主需首次重建。每个实例保存一个活动选择的索引和待选值。投影替换时清除临时选择，回滚保留原值。已提交值由 Rust 模型持有。不能把弹层保持打开当作热更新承诺。
- M29.2 `c814ef2` 在绑定和投影后、混排检查前分类。源标签参与类型选择器，布局使用已有 div/span。nav 生成 Navigation，section、article、main、aside、header、footer 仅提供块布局、样式身份和子树，不生成缺乏等价原语的地标。strong、b 在作者级联前使用 700 字重。未增加新绘制 API、第三方样式特判或像素修正。
- 专用热更新样例首次失败于独立 strong 和控件同级。修复后有独立控件时，显式行内节点可作为独立文本叶，缩进空白不参与布局。原始句子夹入控件仍需显式分块，段落内嵌按钮继续报错。纯文本混排使用已有 run 布局。

## 实测

|检查|结果|
|---|---|
|`cargo test --locked --workspace`|210 通过，39 默认忽略，0 失败|
|`cargo clippy --workspace --all-targets --locked -- -D warnings`|通过|
|`python tools/m29-tags.py <cli> <输出目录>`|Rust native、TS 和 JS 各配 QuickJS 与 V8，共五组，每组选择及进度 19 步、结构和文字 10 步，合计 145 步通过|
|`apps/cli/tests/tag_contracts.rs`|注册与查询一致，拒绝孤立、重复、动态选项、多选、混排交互和冲突角色|
|`python tools/check-rust-no-vm.py <cli> <新目录>`|原生 test/build 无脚本 VM，混合对照检测到引擎|
|`tools/check-rust-watch.ps1 -Binary <cli> -Saves 30`|普通计数器 P50/P95/最大值为 216/239/246 ms|
|同命令追加 `-Tags`|[新标签示例](../examples/rust-counter/Tags.rv) 为 225/243/243 ms，最终按钮可更新计数|

热更新每组先预热一次，连续改变模板文字与 CSS 间距。实测开启 rustc 和链接器记录，初次构建后日志字节数不增加，CLI、宿主、窗口、进程总数和可执行文件身份保持一致。统计是保存到自动化观测的耗时，含监听与轮询。两组各一次短测，不能推断 GPU 帧率、长期内存或性能回归。原始输出在本机 `target/m22/rust-first/m29/final`，含 tags、workspace.log、clippy.log、no-vm、units.log 和两份热更新日志。

## 限制与后续

Rust select 要求可写字符串 v-model，局限于静态单选。change 可接受提交的字符串。动态行、无模型默认选择、原生多选、与内建点击处理器叠加以及多个弹层之间的焦点竞争均不计入本次通过。键盘移动按选项数扫描，极长列表需另评。进度条验证语义范围和模型更新，未做浏览器逐像素或动画验收。文字覆盖验证独立字重、作用域覆盖、嵌套文本更新，未实测读屏或跨平台视觉。JS 和 TS 的开发热更新沿用 M27，本轮五组对照为运行测试。

下一步保留 M29.3 的控件行为和外观分离，合入 CSS UI 工作后重新跑原六库、浏览器及局部对照。文档根职责见 CSS-20。M28、M22.13～18 继续暂缓。
