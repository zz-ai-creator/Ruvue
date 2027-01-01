# 展示资源访问与 URL 契约审计

审计基线为 Ruvue `c1fd0b15`，Ruvis `2d6b4f7`，随库源码固定于 `4fa7e9e`，后续 Ruvis 提交仅改文档。本文记录设计与验收条件，不开放 API。支持状态以同版本 CLI 的 liteContract 为准。

## U0–U2 实施记录

前一节和下文的“现有路径”描述原审计基线。当前分支执行以下范围。

- U0 使用内置 ImageLoader 测试、SVG 包路径检查与文档字体三帧恢复作为基线。新增 tools/events/resource_identity.py 覆盖自定义资源根目录，比较 copy 和 embed 各自的 RVUI 与静态宿主。测试只生成本地 SVG，检查两个实例的有效色块及全帧一致性。没有引入全局资源缓存或针对传输的性能计数器。
- U1 使用纯 Rust parsec-url 0.4.1。原有间接依赖 url 2.5.9 在相同的 987 个解析向量中出现 59 处差异，不能直接作为标准实现。URL 与参数集合共享同一份记录，查询列表延迟解析。getter 为跨锁持有而返回自有字符串，修改参数时需重新序列化查询。公开字符串构造与属性写入，尚无序列、记录初始化器或可变迭代器。CLI 的参数验证只检查类型与签名，解析失败按对应方法报告。
- 验收数据来自 [WPT url/resources](https://github.com/web-platform-tests/wpt/tree/52f566c6b35484e59055aabe7ec7314bc90188a1/url/resources)，两份文件及许可证在 crates/ruvue-web/tests/wpt。tools/web-seal.py 核对摘要，Rust 测试核对数量和结果。987 个解析、284 个 setter 不代表完整浏览器行为或全部 Web IDL。
- U2 仅为图片和字体资源解析增加 /assets/ 与 asset:///。二者映射到各包实际配置的资源目录，使用同一 @assets/ 清单键，保留包命名空间。拒绝非空主机、越界、点段、查询、片段、编码分隔与二次解码。静态和动态图片沿用有限表，动态键不能触发磁盘搜索。字体导出通过 package.metadata.ruvue.fonts 声明，只识别 TTF/OTF。清单 kind 按扩展名分类，不替代解码。RVUI 47 以可选路径区分开发文件与应用提供器，旧格式需要重新生成。copy 的开发视图仍读取源文件，静态 CLI 交付使用分发目录。Cargo 应用不支持 copy。
- 通用 URL 不触发请求。图片和 CSS 背景共用工作线程，字体通过显式清单和同步字节读取接入。应用注册 ResourceProvider 可处理两种资源，ImageLoader 仅处理图片。未找到包内资源不回退到外部加载。详见[资源调用约束](../images.zh-CN.md)。RVUI 49 在根字体清单中记录字重范围和有序来源，样式变体掩码只引用匹配字面。仅加载来自可信构建的开发文档，路径由编译器解析，RVUI 不充当文件沙箱。应用仍须逐项授权外部包键和 URL。顶层多来源 @font-face 与 Tasks::load_font 已接入，见[字体范围](../web-api.zh-CN.md#文档字体)。自动下载和任意本地路径未开放。以下规划与现行入口冲突时，以当前机器契约为准。

## 决策

统一 URL 语义、资源身份、授权与字节交付，保留按用途分开的解码、布局和事件。首选复用图片任务和构建清单。标准 URL 是地址值，资源提供器是应用授予的读取能力。解析成功不授予访问权。Ruvue 不增加文件浏览、通用 HTTP、下载或任意脚本执行能力。Rufluent 只声明资源和样式，Ruvis 只消费已经取得的数据并优先交给 Skia。

## 现有路径与缺口

| 路径 | 已有能力 | 需收敛处 |
|---|---|---|
| [编译器 Resolver](../../crates/ruvue-compiler/src/resolver.rs) | 相对源文件、别名、@assets、依赖包导出、真实路径与包边界检查。Image 只接收 PNG、SVG、JPEG、WebP | 拒绝冒号、前导斜线等，不是标准 URL 解析器。缺 Font 分类。组件和 Rust 导入保留原有严格规则 |
| [构建与交付](../../crates/ruvue-build/src/project.rs) | 遍历资源目录，流式计算 SHA-256，生成包命名空间资源键。embed 借用静态数据，copy 读取安装目录 assets/摘要，external 交给应用 | 收集所有文件不等于允许各类引用。copy 使用摘要作文件名，生成读取函数未重新核实内容。应用回调与内嵌索引未共享一种返回类型 |
| [图片生成](../../crates/ruvue-backend-ruvis/src/emit/images.rs) | 静态引用及动态有限表复用 Resolver，记录构建输入 | 字符串包含 :// 的判断不能表达 data: 等语法。external 条目仍先要求真实文件，不能据此声称支持任意外部键。使用表达式前缀判断来源易漂移 |
| [图片传输](../../crates/ruvue-runtime/src/images.rs) | 全进程 OnceLock 注册 ImageLoader，load 返回 Vec，load_cancellable 默认回到 load。没有内置传输 | external_image 与工作线程共享加载和大小检查 |
| [生成宿主](../../crates/ruvue-backend-ruvis/src/emit/images.inc) | 两端容量各 2 的有界队列，相同文件键或源串共享在途票据，最后订阅者释放时取消。成功解码的图片可复用 | CSS background 同步 get 和解码，有独立 32 MiB 缓存。copy 或 external 可能阻塞 UI。两个入口不能简单共享图片事件或直接统一缓存 |
| [SVG](../../crates/ruvue-backend-ruvis/src/emit/runtime.inc) | 外部 SVG 随 Image::decode 走普通图片。内联模板经 template、painted 和 svg_for_web，依赖动态几何与当前色 | [Ruvis](../../vendor/ruvis/crates/ruvis/src/ui.rs) 两种 SVG 路径有不同的像素处理。保留禁止外部子资源的限制，内部 #id 不触发提供器 |
| [文档字体](../../crates/ruvue-runtime/src/app/references/fonts.rs) | FontFace 消费 Vec，Arc 保持对象身份。[UI 端](../../crates/ruvue-backend-ruvis/src/emit/web.inc) 添加时解码，持有 Typeface，撤销失效。16 个对象、每份 16 MiB、同族单对象 | CSS 字面由资源线程解码，按同族不重叠字重匹配。手动注册在 UI 线程解码。不得把 URI 当成字体字节，也不能在同步监听中修改集合 |

## URL 与 Web IDL Lite

行为基准为 [WHATWG URL `6.1](https://url.spec.whatwg.org/#url-class) 和 [Web IDL USVString](https://webidl.spec.whatwg.org/#idl-USVString)。Web IDL 规定接口与转换，解析、序列化和属性算法按 URL Standard。资源系统先在内部使用同一实现。后续仅通过 `ruvue::web::Url` 暴露已验证成员，机器键仍为 `URL`。不以资源解析器冒充 URL。

| 标准成员 | Rust 候选与可验收行为 |
|---|---|
| URL(url, base?) | `Url::new(url: &str, base: Option<&str>) -> Result<Url, TypeError>`。先解析提供的 base，即使 url 绝对也不能跳过无效 base。None 表示省略，Some("") 是空字符串。失败映射 TypeError，不能改为 DOMException |
| URL.parse、URL.canParse | 同参 `parse` 返回 Option，`can_parse` 返回 bool。与构造器共享解析，失败分别为 None、false。均不访问文件、DNS 或资源表 |
| href、stringifier、toJSON | `href()`、Display、`to_json()` 生成相同的标准序列化字符串，不能输出物理路径、内部键或额外 JSON 引号 |
| origin、protocol、username、password、host、hostname、port、pathname、search、hash | 首批候选仅 getter。origin 只读，按标准处理不透明来源。协议带冒号，host 含非默认端口，hostname 不含端口。search/hash 注意空值与 href 尾部空分隔符的区别。不得在 getter 中脱敏改变实际值，诊断单独脱敏 |
| 可写属性 | 分成员冻结写入。href 无效赋值应抛 TypeError，其他 setter 按各自状态机处理无效输入及无操作，不能统一吞错或统一报错 |
| searchParams | 冻结至 URLSearchParams 能保证 SameObject、重复键顺序、双向实时同步和表单编码。不得返回 Map 或快照。对象 URL 和 Blob 注册不在此次范围 |

Rust 的 &str 已是有效 Unicode 标量序列。若未来接收 UTF-16，先按 USVString 替换孤立代理。ruvue-web 使用 parsec-url 实现解析，不直接重新导出依赖类型。逐项核对 IDNA、特殊与非特殊方案、空 host、默认端口、file 与盘符、反斜线、点段、编码分隔符、空查询及不透明路径。不得假定库与浏览器完全等价。

固定 WPT 仓库版本、URL 规范快照及用例摘要，从 [url/resources](https://github.com/web-platform-tests/wpt/tree/master/url/resources) 导入 urltestdata.json，后续增加 set 引用与 URLSearchParams 测试。区分 WPT 测试夹具的 null 基址与实际字符串 "null"。逐成员报告目标、通过、失败、未测和排除原因。公示前全部声明范围通过，未声明参数默认拒绝。不能将资源白名单拒绝计为 URL 解析失败或 WPT 通过。

## URI 解析与授权流程

1. CSS 解析层处理 url() 的引号、转义及语法，保存声明来源。按 [CSS Values ` URLs](https://www.w3.org/TR/css-values-4/#urls) 外部样式相对于声明所在样式表，导入链逐层换基址，内联样式相对于组件。图像属性使用所属模板基址。不能按最终窗口、当前目录或导入方统一解析。
2. 编译器分配包内逻辑基址。明确的 @assets、别名和依赖导出只在包语法入口解析，映射到稳定资源标识。标准 Url::new 永远不识别这些别名。保留原始来源用于诊断和越界检查，不能只检查规范化后已折叠点段的结果。
3. 正常解析 URL 后按用途和授权域检查，生成规范键。包内键独立保存包身份，不能把自定义 scheme 的 origin 当成隔离键。拒绝凭据、非允许 authority、歧义分隔、越根、NUL 和二次解码。百分号解码只在映射包路径分段时执行一次，禁止解码出的路径分隔符。保留现有 canonicalize、符号链接和依赖导出检查。默认不接受查询或片段作为包文件名。
4. 先按清单决定交付模式，未授权或找不到资源时不尝试其他域，不回退到进程工作目录。应用自定义 scheme 仅在显式注册后可用，错误分清语法、拒绝、缺失、过大、取消、类型不符和解码失败。

| 输入 | 资源策略，均为拟议范围 |
|---|---|
| ./、../ | 支持合法包内相对路径，禁止跨包逃逸 |
| /assets/、asset:/// | 首批候选映射当前包已声明的 assets 根。前者保留标准绝对路径解析，后者只接受空 authority。禁止映射系统根。避免与已有 @assets 键形成三份资源 |
| file:、盘符、UNC | URL 值按标准处理。资源层默认拒绝，未来 file: 仅可经应用明确授权的提供器，框架不从任意 URI 打开文件 |
| data: | 暂缓。若开放，仅允许明确 MIME、编码及体积预算，计入解码后内存。与 SVG 内部受限嵌入策略分离 |
| http:、https: | 图片仅通过应用注册的 ImageLoader 加载，其他用途默认拒绝 |
| local()、#id | local() 是系统字体匹配语法，首期冻结。SVG 文档内片段保持局部解析，二者均不走文件加载 |

## 复用与零复制

选择改造 ImageLoader 的任务与取消机制，不扩展为接受任意字符串的全局文件读取器。应用启动时提供有作用域的 ResourceProvider，绑定宿主或应用实例，文档持有可撤销订阅。共享的 Request 至少包含规范地址、资源种类、所属包与授权域、大小预算、版本和取消信号。返回静态切片、移动的 Vec 或共享只读所有者三者之一，另带媒体类型与可选版本。扁平字节直接借用，跨线程只移动所有者或克隆引用。类型留在宿主扩展层，不放进 Web IDL。迁移完成后移除旧入口，不保留第二套回调。

- embed 直接借用 include_bytes，copy 由固定交付清单读取一次并按摘要校验，external 从应用取得所有权。无本地实体的资源由显式清单声明，禁止构建期探测应用资源。只允许预先验证的静态数据走同步获取。CSS 外部背景改用现有有界队列和完成唤醒，保留原背景直到成功提交，不产生 img 事件。
- 复用键包含授权域、包、用途、地址、提供器版本或内容摘要。授权前不查共享缓存。无稳定版本的外部结果只合并同一轮在途请求。解码结果另按格式、SVG 着色与几何、字体索引与轴等区分。缓存不保存订阅者，不跨窗口共享字体注册关系。等待者全部退出再取消，过期结果按文档世代与槽位世代丢弃。撤销不取消其他文档仍在使用的资源。
- [位图解码](../../vendor/ruvis/crates/ruvis/src/ui/resources.rs) 用 Cursor 借用编码数据，解码像素必须分配，Image 克隆共享 Arc。SVG 解析树、动态模板和着色字符串可能分配。字体用 [Typeface::from_bytes](../../vendor/ruvis/crates/ruvis/src/ui/text.rs) 与 Skia Data::new_with_owner 保活，避免为内嵌字体先 to_vec。不要为得到 Arc 切片而重新复制整份 Vec。只承诺消除框架可控的编码字节副本，不承诺解码、GPU 上传或排版无分配。
- 资源变化沿现有编译输入、RVUI 和热更新事务传播。复用清单索引，不将同一大块数据塞进每个节点或重复序列化。保持当前图片 32 MiB 和字体 16 MiB 上限，并分别限制像素、SVG 展开、在途总量和解码缓存。测试分开统计逻辑请求、真实获取、解码、整块复制字节、峰值与首次可见时间。

## 实施顺序与验收

| 阶段 | 交付与退出条件 |
|---|---|
| U0 | 固定当前双宿主图片、SVG、字体和取消行为，建立同资源多视图、跨包同名及卸载基线。记录实际复制次数，不能用源码推算替代实测 |
| U1 | 在纯 Rust 层验证 URL 标准算法、WPT 和 CLI 参数契约。单独测试可解析但不可读取、绝对地址配无效 base、包根逃逸、编码和导入链。只开放已验收成员 |
| U2 | 扩展现有 Resolver、ResourceKind、项目导出和清单。证明 embed、copy、external 身份一致，修改单项只失效相应输入，两个宿主同一选择结果 |
| U3 | 统一提供器与任务取消，迁移 img、背景和外部 SVG。验证并发只取一次、失败不入缓存、换源不回写、末位取消、跨域隔离和原像素基线。保留 SVG 禁止子请求 |
| U4 | 依据 [CSS Fonts 3](https://www.w3.org/TR/css-fonts-3/#font-face-rule) 实现 @font-face 独立规则，首批限定 font-family、src 的包内 url() 有序列表、已验证的 TTF/OTF 与 format 提示、normal 400。解析合法但不支持的来源不能触发读取，跳过候选并记录诊断，全部失败保留回退。禁止将 at-rule 展开到每个元素 |
| U5 | 按 [CSS Font Loading 3](https://www.w3.org/TR/css-font-loading-3/#font-face-set) 区分 CSS 连接条目与手动对象，样式表管理连接与移除。has 可见，delete 不能移除 CSS 所有条目。先解决同族冲突与声明顺序，再开放样式表接入。热更在隔离场景验证后提交，失败保留上一代。验证正文、编辑器、撤销、同名冲突、空集合及双宿主逐像素恢复 |
| U6 | 再评估同族多字重、斜体、local() 精确匹配、加载时序及事件。不能把族名匹配当作本地完整字体名，不能把资源到达当作布局完成。缺少证据时不开放 ready、load、check、Canvas 联动或系统字体枚举 |

U3–U6 仍待独立评估。
