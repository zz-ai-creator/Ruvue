# WR0–WR8 WebRef 标准归属审计

基于 standard-api 的 [能力快照](../reference/capabilities.json) 与 [RA 矩阵](style-matrix.json)。[逐项差异](webref-audit.json) 只用于审计。公开能力继续由同版 CLI、Lite 参数约束和宿主条件判定。WR3–WR5 已重新采集 CLI 快照。

## WR0 固定输入

在 tools/webref 使用 Node 22+、npm 和 Python 3.11+。四包分别锁定 idl 3.88.3、css 8.8.4、elements 2.9.2、events 1.30.1，webidl2 24.5.0。版本、来源与 SHA-512 完整性见 [锁文件](../../tools/webref/package-lock.json)。四包独立发布，不能推断属于同一规范日期。遵循 [WebRef 上游许可](https://github.com/w3c/webref/blob/main/LICENSE)，不分发生成的全量索引。

```sh
cd tools/webref
npm ci --ignore-scripts --no-audit --no-fund
npm test
```

npm 缓存已具备锁定包时可加 --offline。日常 Cargo 构建无需这些依赖。npm test 从现有源码和证据重算 RA 矩阵，比对已保存矩阵、锁定数据和报告，生成本地 index.json。更新时先审核上游变更，再用 npm run audit 重建报告并审阅差异。RA 证据变化时先在仓库根运行 python tools/style_matrix_audit.py。需要随本工具保留这份脚本与矩阵。

## WR1 统一索引

索引按规范短名保留 IDL 定义、partial、重载、参数与返回类型，按 includes 和继承查找成员。FontFaceSet 的集合方法单独识别。CSS 保留属性、函数、类型、选择器和 at-rule。元素、事件保留同名多定义。报告的 indexHash 为紧凑 JSON 的 SHA-256。

本版共有 2854 个 IDL 名称、842 个 CSS 属性名、239 个元素名、325 个事件名。继承、includes 两端、元素接口、事件接口与目标六类引用均可解析。未递归验证全部参数类型、CSS 值语法或事件行为。缺省冒泡信息保持未知。

## WR2 局部清单对上游的名称命中率

| 分母 | 命中 | 解读 |
|---|---:|---|
| 本地标签 | 70/75（93.3%） | 仅 HTML 规范条目。svg、switch、text 在 SVG2 有同名项，不能推断命名空间或原生控件语义。drawing、surface 独立登记 |
| CSS 矩阵 | 519/524（99.0%） | 余项为 --* 自定义属性族、3 个 -moz- 拼写及 -ms-user-select。包含被拒绝探针 |
| Web Lite 白名单 | 42/43（97.7%） | Element.setSelectionRange 应核对 HTMLInputElement 和 HTMLTextAreaElement，复核密码框、UTF-16 边界及失败返回 |
| 事件清单 | 75/76（98.7%） | search 无命中。全目标接口集合差异 14 项，其中 input 在本地额外列出 Event，需要按控件和触发场景核验 |
| 模板事件去重 | 19/19（100%） | 301 行，去除 Vue 修饰符。未证明目标、取消与传播一致 |
| DOM、CSSOM、Typed OM 候选 | 14/14、18/19、30/30 | CSSStyleProperties.* 是通配符。63 项均未在 Lite 白名单直接列出 |

2172 行标签组合另有 Vue 指令 60 行和待核对属性 1811 行（83 种名称）。内容属性、别名、ARIA、通配符和 IDL 反射需分开判定。20 项 Vue 候选和 70 个 Electron 成员独立管理。

CSS 静态证据按属性归并为仅接受 233、仅拒绝 248、reset-rejected 15、接受与拒绝并存 2、接受与警告并存 3、未知 23。24 项有响应式线索，24 项有动画线索，4 项快照读取，17 项 HMR 候选。各列可重叠，未知不等于不支持。具体标签、值和来源取 RA 矩阵 refs。禁止把上述比例用于声明浏览器兼容性或开放新成员。

## WR3–WR5 契约

Lite 按 profile 发布状态、精确白名单、平台和已审核的 Rust 签名判断。参数校验仅接受完整位置数组，严格 JSON 解析一次，按参数个数唯一选择签名，拒绝重复字段与未声明值。查询 web.Element.setSelectionRange 的 standardReceivers 可查看标准接收者，未新增接口或放宽参数。

ruvue capabilities --json 的 propertyRegistry.properties 为唯一聚合入口。probe 是 cssContract.probes 的零基索引，declarationKey 表示当前静态解析器的归一化结果，inlineSlot 是运行时样式槽。两个字段不能互换。scalar 表示允许标量变量绑定的目标。animation 和 transition 来自 cssLite。缺失的字段不表示已获准。解析器、模板编译器与生成宿主共用 ruvue-css/src/properties.rs 中的对应规则，无需在应用中加载 JSON。

模板编译与 inspect 共享属性别名。attributeState 仅列出初始值和当前状态有区别的情况。按 [HTML input](https://html.spec.whatwg.org/multipage/input.html) 和 [option](https://html.spec.whatwg.org/multipage/form-elements.html#the-option-element) 区分 defaultChecked、defaultValue、defaultSelected 与当前值。textarea.value 和 input.indeterminate 只标当前状态。具体 input 类型和脏值标志仍影响行为。

报告 attributeRelations 将 1811 个标签属性组合归为 Web IDL 显式 Reflect 1080、仅有同名或对应 IDL 属性 468、原生 75、dataset 族 68、默认与当前值 3、仅当前值 2、未确定 115。原生 canvas 不参与 HTML 归属推断。仅 IDL 属性与未确定项保留人工核对，禁止按名称推导可写性。详见 [HTML 属性反射](https://html.spec.whatwg.org/multipage/common-dom-interfaces.html#reflecting-content-attributes-in-idl-attributes)。

## WR6–WR8 标准证据与更新

[Lite 速查](../reference/lite.zh-CN.md)和 [AI 契约](../reference/lite.json)由同版 CLI 的 `api lite` 生成。使用 `ruvue api event.input --json` 查看 Rust 派发字段与 UI 目标证据。派发来自 eventContract，声明来自 WebRef。Rust 接收者、参数、约束、生命周期和失败语义仍由 nativeBinding 决定。标准 IDL 和摘要用于逐签名审阅，signatureVerified 为 false 时不能推导等价。上游重载不能启用 Rust 重载。

事件按 UI 候选目标逐项保存冒泡比较、接口和取消标志。缺省标志为 unknown，条件行为为 conditional。同名事件的不同目标不可合并为行为结论。payload-listed 只核对载荷名。input 的第二个 Event 和 search 缺上游证据。click、wheel、scroll、scrollend、cancel、error 存在至少一条候选标志差异，需结合实际接收对象判读。behaviorVerified 为 false，不凭上游摘要推断时序、默认行为或解绑。现有 Rust 事件与生命周期测试、[URL WPT 固定用例](../../tools/web-seal.py)、原生视觉门禁独立保留。

### 更新顺序

1. 在 tools/webref 使用 npm install --save-exact --ignore-scripts 更新指定包。使用 npm ci --ignore-scripts 安装锁定包。
2. 仅当 Rust 能力变化时，先在根目录执行 cargo ui-dev、python tools/docs.py target/debug/ruvue.exe --webref-inputs 和 python tools/style_matrix_audit.py。
3. 在 tools/webref 执行 npm run diff，默认与 Git HEAD 比较，也可用 npm run diff -- BASE 指定基准。审阅来源、成员签名、事件目标及差异后运行 npm run audit 和 npm test。生成的 apps/cli/src/webref.json 只携带当前范围内的标准证据。
4. 回到根目录重建 CLI，运行 python tools/docs.py target/debug/ruvue.exe，随后加 --check 复核。将源码、锁、投影和文档一起提交。日常构建不访问 npm。
5. GitHub scope 日志与摘要按合入基准列出变化。reference 在 contracts 和 generated 计划下独立重算报告和 CLI 投影，再由文档检查核对 CLI、能力快照和 AI 描述。差异报告供评审，自动门禁检查一致性，不代替人工批准。
