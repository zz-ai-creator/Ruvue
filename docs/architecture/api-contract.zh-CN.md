# 原生能力与 Web 脚本契约

Ruvis 负责解码、像素、布局和原生资源。

## AI 生成代码前必须检查 Lite 契约

Ruvue 只对齐 **Web IDL Lite** 和 **Electron Lite** 的最小展示子集。任何超过明确范围的尝试都可能导致编译或运行错误。不得凭浏览器或 Electron 经验补全未声明的对象、属性、方法、参数、事件或行为。

执行 `python tools/doc_query.py native input` 获取元素及 `liteContract`。执行 `python tools/api_lite_report.py --member Document.getElementById` 查阅单项审计。键区分大小写。不存在的键返回 `unknown` 和 `deny`。两个工具使用同一份规则。

- `scope` 仅说明职责。只有入口已发布、`allowedMembers` 明确列出对应签名、当前版本与宿主条件全部满足且成员允许调用时，才能为该入口生成代码。字段缺失、版本无法核对或信息冲突时一律停止生成该调用。
- 当前 `ruvue::web` 和 `ruvue::electron` 尚未发布，两个目标入口的允许清单为空。`auditStatus` 描述迁移盘点，不能授权调用。现有原生路径仍按同版本 CLI 查证，不能将原生方法直接改写成目标路径。
- 迁移时由同一发布契约生成允许清单和成员决策，同步接入 CLI 的 API、能力和单项查询。部分支持只放行列明的签名、参数子集、平台、时序和错误语义。未登记的重载、未测的行为及范围外服务不放行。文件和网络由应用自行实现。

## 判断是否可用

1. [开发快照](../../vendor/README.md)固定来源提交。[基线](../../tools/api-baseline.json)分别记录包版本、UI 协议、源码摘要、可选 feature 和 Rust 声明摘要。相同 Cargo 版本不能替代源码校验。
2. Cargo 的 package.metadata.ruvis 描述编译时集成能力。生成宿主要求协议 1 和 image-cache-lookup 1 等必要能力。Ruvis 的 ui::CAPABILITIES 描述当前目标和 feature 下的能力。两组清单的交集要求版本一致，独有条目按所在层解释。
3. 对应用使用匹配版本的 ruvue capabilities --json、类型声明和[脚本说明](../web-api.zh-CN.md)。已支持项按明确行为使用。条件支持项先核对平台、feature、宿主和时序。原生扩展单列。未声明或被排除的行为不计为 Web 兼容。
4. 版本或能力不符在构建时拒绝。Web 调用按接口约定返回空值、失败或抛出异常。Rust 端可用 Host::take_web_error 消费最近一次传输或注册错误。区分过期、断连、队列饱和、不支持、资源上限和回调异常。不要把失败当作成功的空快照。

## 数据有效期

| 资源 | 所有者与时序 | 失效和释放 |
| --- | --- | --- |
| 布局与视口 | 使用已提交快照，异步写入可能尚未反映 | 不承诺同步刷新布局 |
| Surface | 来源保留最新帧，最多一个活动订阅。接收方取得 Vec 并缓存准备好的共享句柄 | 重挂复用。来源释放后弱端点不能再提交或获取帧 |
| 图片 | 本地不可变版本先查 LRU。位图按像素预算保留，SVG 只保留弱引用。动画解码期间借用可回退的编码流 | 同路径编辑触发完整视图更新。新版本替换旧绑定，过期票据不得回写。最后一个订阅释放后取消作业。已发出的图像句柄可在淘汰后继续使用 |

## 更新与复核

在 Ruvue 根目录运行以下命令。最后一条使用同级独立工作树校验 Git 对象和全部快照输入，不受检出换行符影响。

~~~powershell
python -B tools/verify_ci.py renderer vendor/ruvis
cargo test --locked -p ruvue-compiler --example api_surface
python -B tools/ruvis-inventory.py ../Ruvis-standard-api
~~~

Web 封版脚本直接核验库内基线，不要求相邻仓库。使用 --list 审查声明后再用 --write 更新。扫描覆盖源文件中的公开声明、分组导出、trait、impl 和宏定义或调用，包含条件编译项。未展开宏，也不推断最终可达性。

更换快照需同时更新来源、输入清单、能力配置、构建及 CI 摘要并核对锁文件。视觉验收沿用原图和原阈值，新渲染器仍须通过比对。性能与功能分别按 [WPT 及像素基准](../../tools/wpt/README.md)复核。
