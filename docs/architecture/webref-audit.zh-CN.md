# WR0–WR2 WebRef 标准归属审计

基于 Ruvue 002cf5f6 的 [能力快照](../reference/capabilities.json) 与 [RA 矩阵](style-matrix.json)。[逐项差异](webref-audit.json) 只用于审计。公开能力继续由同版 CLI、Lite 参数约束和宿主条件判定。本轮未运行应用或重新采集 CLI 快照。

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
| CSS 矩阵 | 501/502（99.8%） | 余项 --* 是自定义属性族。包含被拒绝探针 |
| Web Lite 白名单 | 42/43（97.7%） | Element.setSelectionRange 应核对 HTMLInputElement 和 HTMLTextAreaElement，复核密码框、UTF-16 边界及失败返回 |
| 事件清单 | 75/76（98.7%） | search 无命中。全目标接口集合差异 14 项，其中 input 在本地额外列出 Event，需要按控件和触发场景核验 |
| 模板事件去重 | 19/19（100%） | 301 行，去除 Vue 修饰符。未证明目标、取消与传播一致 |
| DOM、CSSOM、Typed OM 候选 | 14/14、18/19、30/30 | CSSStyleProperties.* 是通配符。63 项均未在 Lite 白名单直接列出 |

2172 行标签组合另有 Vue 指令 60 行和待核对属性 1811 行（83 种名称）。内容属性、别名、ARIA、通配符和 IDL 反射需分开判定。20 项 Vue 候选和 70 个 Electron 成员独立管理。

CSS 静态证据按属性归并为仅接受 233、仅拒绝 248、reset-rejected 15、接受与拒绝并存 2、接受与警告并存 3、未知 1。24 项有响应式线索，24 项有动画线索，4 项快照读取，17 项 HMR 候选。各列可重叠，未知不等于不支持。具体标签、值和来源取 RA 矩阵 refs。禁止把上述比例用于声明浏览器兼容性或开放新成员。

## 迁移顺序

1. WR3 先按标准所有者、参数、宿主和目标拆开选区与事件差异。每条转换都要有正反用例。未审核默认拒绝。
2. WR4 以 501 个具体名称为入口，单列自定义属性族，复用已有探针逐值验证解析、级联、布局和绘制。确认等价后才替换手写定义。
3. WR5 按命名空间及元素核对 83 种属性，区分初始值、当前值、反射与 Vue 绑定。先验证 input、textarea、checked 和 value。
4. WR6 逐目标比对事件接口、默认行为、时序与解绑，逐签名核对 Web Lite。候选项不自动开放。
5. WR7–WR8 由已审核契约生成 CLI 和文档，固定规范与 WPT 版本，加入漂移检查。行为与渲染继续独立验收。
