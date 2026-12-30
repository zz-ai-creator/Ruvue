# 原生能力与 Web 脚本契约

Ruvis 负责解码、像素、布局和原生资源。Ruvue 负责 Web 语义、句柄失效、任务投递和 JS/TS 绑定。纯 Rust 不依赖 VM。

## 判断是否可用

1. [开发快照](../../vendor/README.md)固定来源提交。[基线](../../tools/api-baseline.json)分别记录包版本、UI 协议、源码摘要、可选 feature 和 Rust 声明摘要。相同 Cargo 版本不能替代源码校验。
2. Cargo 的 package.metadata.ruvis 描述编译时集成能力。生成宿主要求协议 1 和 image-cache-lookup 1 等必要能力。Ruvis 的 ui::CAPABILITIES 描述当前目标和 feature 下的能力。两组清单的交集要求版本一致，独有条目按所在层解释。
3. 对应用使用匹配版本的 ruvue capabilities --json、类型声明和[脚本说明](../script-api.zh-CN.md)。已支持项按明确行为使用。条件支持项先核对平台、feature、宿主和时序。原生扩展单列。未声明或被排除的行为不计为 Web 兼容。
4. 版本或能力不符在构建时拒绝。Web 调用按接口约定返回空值、失败或抛出异常。Rust 端可用 Host::take_web_error 消费最近一次传输或注册错误。区分过期、断连、队列饱和、不支持、资源上限和回调异常。不要把失败当作成功的空快照。

## 数据有效期

| 资源 | 所有者与时序 | 失效和释放 |
| --- | --- | --- |
| 布局与视口 | 使用已提交快照，异步写入可能尚未反映 | 不承诺同步刷新布局 |
| Surface | 来源保留最新帧，最多一个活动订阅。接收方取得 Vec 并缓存准备好的共享句柄 | 重挂复用。来源释放后弱端点不能再提交或获取帧 |
| 图片 | 本地不可变版本先查 LRU。位图按像素预算保留，SVG 只保留弱引用。动画解码期间借用可回退的编码流 | 同路径编辑触发完整视图更新。新版本替换旧绑定，过期票据不得回写。最后一个订阅释放后取消作业。已发出的图像句柄可在淘汰后继续使用 |
| ImageData | 上传快照独立。读回由 V8 接管当前精确容量的缓冲区，QuickJS 复制进受配额限制的堆 | 原数组修改不影响已提交像素，读回互相独立。VM 销毁释放宿主引用 |

## 更新与复核

在 Ruvue 根目录运行以下命令。最后一条使用同级独立工作树校验 Git 对象和全部快照输入，不受检出换行符影响。

~~~powershell
python -B tools/verify_ci.py renderer vendor/ruvis
cargo test --locked -p ruvue-compiler --example api_surface
python -B tools/ruvis-inventory.py ../Ruvis-standard-api
~~~

Web 封版脚本直接核验库内基线，不要求相邻仓库。使用 --list 审查声明后再用 --write 更新。扫描覆盖源文件中的公开声明、分组导出、trait、impl 和宏定义或调用，包含条件编译项。未展开宏，也不推断最终可达性。JS/TS 类型仍由 tools/web-seal.py 的冻结摘要校验。

更换快照需同时更新来源、输入清单、能力配置、构建及 CI 摘要并核对锁文件。视觉验收沿用原图和原阈值，新渲染器仍须通过比对。性能与功能分别按 [WPT 及像素基准](../../tools/wpt/README.md)复核。
