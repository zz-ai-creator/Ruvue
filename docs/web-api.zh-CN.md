# Web API 与原生扩展

[English](web-api.md) · [文档](README.zh-CN.md) · [宿主操作示例](guide/native-host.zh-CN.md)
用 `ruvue api --json` 查看完整清单。用 `ruvue api Element.getBoundingClientRect --json` 查询单个成员，核对 `rust`、`level` 和 `timing`。Web 名称用于检索，Rust 调用以当前契约为准。

## 文档字体

在普通任务中传入应用提供的字体字节。CSS 使用 `font-family: BrandText`，撤销时调用 `doc.fonts().delete(&face)?`。`has` 和 `delete` 按对象身份判断，clone 保持身份。注册和撤销在 UI 线程确认，布局在下次呈现更新。同步事件内可查询，修改会返回 `FontMutationDuringDispatch`。

每文档最多 16 个，单份非空字节最多 16 MiB。构造时移动字节，加入时由 Skia 解码第 0 个字面，失败不改变集合。每族一个对象，重复加入同一对象幂等，另一个同名对象返回 `FontFamilyConflict`。名称以 ASCII 字母开头，限 64 个字母、数字或连字符，排除通用族、CSS 保留字、Arial 和 Consolas。仅适用于 Scene 正文与编辑器。暂不支持 Canvas 联动、URL、CSS @font-face、加载事件或 ready。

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
