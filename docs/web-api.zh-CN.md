# Web API 与原生扩展

[English](web-api.md) · [文档](README.zh-CN.md) · [宿主操作示例](guide/native-host.zh-CN.md)
用 `ruvue api --json` 查看完整清单。用 `ruvue api Element.getBoundingClientRect --json` 查询单个成员，核对 `rust`、`level` 和 `timing`。Web 名称用于检索，Rust 调用以当前契约为准。

## URL 与查询参数

Url 仅解析地址，不会读取文件或发起请求。new 返回 Result，parse 返回 Option，can_parse 返回 bool。省略基址用 None。search_params 返回同一个实时参数集合，UrlSearchParams::new 接收表单编码字符串。暂不开放记录、序列构造及迭代器。示例中的查询串用于演示地址操作，包内资源引用禁止查询和片段。

图片可用 asset:///icons/logo.svg 或 /assets/icons/logo.svg，指向当前包的资源根。不要用 asset://icons/logo.svg，其中 icons 是主机。字体清单支持 TTF 和 OTF，FontFace::new 接受应用传入的字节，也可以通过[资源提供器](images.zh-CN.md)构造字体。

~~~rust
let url = ruvue::web::Url::new("../logo.svg", Some("asset:///icons/ui/"))?;
let params = url.search_params();
params.append("label", "a b");
assert_eq!(url.href(), "asset:///icons/logo.svg?label=a+b");
~~~

## 文档字体

在普通任务中传入应用提供的字体字节。CSS 使用 `font-family: BrandText`，撤销时调用 `doc.fonts().delete(&face)?`。`has` 和 `delete` 按对象身份判断，clone 保持身份。注册和撤销在 UI 线程确认，布局在下次呈现更新。同步事件内可查询，修改会返回 `FontMutationDuringDispatch`。

每文档最多 16 个，单份非空字节最多 16 MiB。构造时移动字节，加入时由 Skia 解码第 0 个字面，失败不改变集合。每族一个对象，重复加入同一对象幂等，另一个同名对象返回 `FontFamilyConflict`。名称以 ASCII 字母开头，限 64 个字母、数字或连字符，排除通用族、CSS 保留字、Arial 和 Consolas。仅适用于 Scene 正文与编辑器。暂不支持 Canvas 联动、加载事件或 ready。构造器只接收字节。

### 异步字体和 CSS 字体声明

~~~css
@font-face {
  font-family: BrandText;
  src: url("asset:///fonts/Brand.ttf") format("truetype");
  font-weight: 400;
  font-style: normal;
  font-display: swap;
}
.title { font-family: BrandText, "Segoe UI", sans-serif; }
~~~

顶层 `@font-face` 按声明文件解析相对路径。同族可声明多个互不重叠的字重，支持 normal、bold、1–1000 的整数或两个端点。字重按 CSS Fonts 的查找顺序匹配。范围声明会将请求值限制在范围内并传给可变字体的 `wght` 轴，显式 `font-variation-settings` 优先。单段文字共享轴设置，多个可变候选若需不同的自动轴值会在编译时诊断。使用相同范围或显式指定轴值。

~~~css
@font-face {
  font-family: BrandVariable;
  src: url("./fonts/Brand.ttf") format("truetype"), url("./fonts/Backup.otf");
  font-weight: 100 900;
}
.heading { font-family: BrandVariable, sans-serif; font-weight: 650; }
~~~

每条规则按顺序接受 1–8 个 `url()`，支持 TTF/OTF、normal 字形和 swap 显示策略。跳过不支持的格式提示，至少需要一个可用格式。包内路径必须通过构建检查。读取或解码失败再尝试下一来源，成功即停止。外部来源需显式注册 Provider。不支持条件规则、`local()` 或字符区间。按挂载节点计算样式需要异步读取，等待和失败时使用候选列表回退。同一字体资源共享在途加载。最后一个引用离开时取消在途任务或撤销注册。CSS 保留的族名不能通过 `document.fonts.add` 再注册。CSS 与手动注册合计上限 16 个。

Rust 组件可以调用 `tasks.load_font(key, family, source, manifest, apply)`。同一任务键仅交付最新结果，卸载时取消。清单使用生成宿主内的 `ruvue_font_asset`，仅需外部 URL 时传 `|_| None`。应用通过 `ResourceProvider` 授权外部资源。回调收到 `Result<FontFace, String>`，可选择向文档注册。加载成功只代表取得了符合大小限制的字节，解码在注册时执行。

~~~rust
fn install(doc: &ruvue::web::Document, bytes: Vec<u8>)
    -> Result<ruvue::web::FontFace, ruvue::web::WebError>
{
    let face = ruvue::web::FontFace::new("BrandText".into(), bytes)?;
    doc.fonts().add(&face)?;
    Ok(face)
}
~~~

## 元素与几何

在组件动作中用 `tasks.host().document()` 获取当前窗口的文档。按 ID 查询返回第一个精确匹配项。元素上的选择器只搜索后代，结果按树顺序排列。多项查询返回静态快照。重排会保留元素身份，重新挂载会产生新身份，长期持有的引用应检查 `is_connected()`。

`get_bounding_client_rect()` 读取最近一次布局结果，单位为逻辑视口像素，不触发布局。未取得几何信息时返回 `None`。

<!-- mounted-example -->
```rust
fn measured_width(element: &Element) -> Option<f64> {
    element.get_bounding_client_rect().map(|rect| rect.width)
}
```
<!-- mounted-example -->

## 事件与生命周期

可取消的默认动作需要在派发期间调用 `prevent_default()`。停止传播与取消默认动作相互独立。组件声明的事件只通知直接父组件。参见[输入取消](../tools/events/BeforeValue.rv)、[原事件透传](../tools/events/LiveParent.rv)和[同步派发](../tools/events/SyncDispatch.rv)。

## 观察与调度

[布局观察](layout-events.md)按元素跟踪尺寸和交集。使用命名任务时，离开作用域前可用 `tasks.cancel` 取消尚未交付的回调。窗口操作按队列处理，保存命令后立即读取的值可能仍属于上一帧。参见[宿主示例](guide/native-host.zh-CN.md)。

## Canvas 原生批量绘制

`Element::submit_canvas` 一次移交整个 `Vec<Paint>`。调用方已持有 Ruvis Canvas2D 时可用 `ruvue::paint_canvas` 借用绘制命令切片并自行同步场景。仿射变换 `[a,b,c,d,e,f]` 把点映射为 `(ax + cy + e, bx + dy + f)`。Canvas 旋转使用弧度，DOMMatrix 使用角度。

## 验证

[机器可读契约](reference/capabilities.json)、[Rust 成员编译检查](../crates/ruvue-runtime/tests/web_members.rs)和[宿主行为检查](../tools/host-api.py)分别覆盖注册、类型和交互。

## 行内声明所有权

`element.class_list()` 的 `add`、`remove`、`toggle(token, force)` 每次接受一个标记。仅允许修改固定类之后唯一独立的局部 `:class` 标记。绑定值变化时模板重新接管。空标记或含 ASCII 空白的标记会报错。暂不支持任意激活选择器或替换标记。

`element.style()` 仅管理命令式 opacity 声明。用 `get_property_value` 和 `get_property_priority` 读取，用 `set_property("opacity", "50%", "important")` 写入，普通优先级传空串。0–1 数字与 0–100% 百分比统一读回数字。空值先于优先级检查执行删除，无效值和无效优先级不修改声明。`remove_property` 返回旧值。其他属性、动态绑定 opacity 或字符串样式冲突返回 `NotSupportedError`。模板静态规则继续参与级联，通过 `computed_style()` 读取实际结果。卸载或替换模板会清除覆盖。
