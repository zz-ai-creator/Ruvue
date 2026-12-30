# 原生渲染区域与布局

[English](surface.md) · [原生桥接](native-bridge.zh-CN.md) · [布局事件](layout-events.md) · [完整示例](../examples/surface/App.rv)

## 呈现边界

两种模式只负责最终呈现，模板统一为 `<surface :source="preview" />`。场景、图层、绘制、拾取、播放、解码、编辑历史和文件保存均由应用或第三方库实现。需要脚本调用的操作通过普通原生函数导出。Ruvue 管理来源和提交时机，Ruvis 负责布局、适配、裁剪与合成。

| 模式 | 输入 | 适用范围 |
|---|---|---|
| Window | 第三方自行绘制的 Windows 子窗口 | 独立呈现，具有原生层叠限制 |
| Bitmap | CPU 可访问的 RGBA8 成品帧 | 与 UI 叠加、透明合成、圆角、变换和离线截图 |

Bitmap 不规定媒体解码或绘制方式。框架不会自动将原生子窗口回读为 CPU 位图。

## 位图接入

```rust
use ruvue::surface::SurfaceSource;

#[ruvue::export]
pub fn preview() -> Result<SurfaceSource, String> {
    let (source, writer) = SurfaceSource::bitmap();
    writer.submit(2, 1, vec![30, 80, 200, 255, 30, 80, 200, 128])?;
    Ok(source)
}
```

使用 `const picture = preview()`，绑定 `<surface :source="picture" />`。参见[位图示例](../examples/bitmap/App.rv)和[独立生产端](../examples/bitmap/frames.rs)。[重挂示例](../examples/bitmap-toggle/App.rv)只提交一帧，卸载并重新挂载后仍会显示该帧。

- writer 接收从上到下、紧密排列、非预乘 Alpha 的 RGBA8。宽高均为正数，总计不超过 3200 万像素，每像素四字节。错误帧不会覆盖上一帧。
- 每个来源保留最新一帧。首次待处理时唤醒宿主，后续提交只替换待显示帧。Ruvis 接管提交的 Vec 并分块预乘，来源与渲染端共享位图句柄，重挂时可复用。建议按帧大小预留容量。处理中的帧与合成图像可能同时存在，队列深度有限，不保证逐帧显示或全程零拷贝。
- writer 可克隆到后台线程。桌面在重绘前读取，无需 JS 轮询或更新响应式状态。离线命令在绘制时读取。生产线程的停止由应用负责。
- writer 不延长来源寿命。解绑停止通知，来源存活时重挂可显示最新帧。来源释放后提交返回错误。一个来源同时仅绑定一个元素。
- 默认使用帧尺寸作为固有尺寸。Rust 提示和元素宽高可覆盖。几何坐标换算不检测逐像素透明度或圆角命中。

## 原生窗口接入

Rust 适配器通过 `#[ruvue::export]` 导出同步函数，返回 `ruvue::surface::SurfaceSource`。在 setup 中调用一次，在模板中绑定 `<surface :source="preview" class="stage" />`。原生扩展元素不提供 HTML Canvas、DOM 或 JS 绘图上下文。

```css
.stage {
    flex: 1;
    min-width: 0;
    min-height: 0;
    object-fit: contain;
    object-position: center;
}
```

- 使用 CSS 确定展示区域。Rust 可通过 `.with_intrinsic_size(1920, 1080)` 提供固有尺寸。成对的正数 width 和 height 属性可覆盖固有尺寸，支持绑定数值 ref。未提供固有尺寸时跟随内容区。渲染器自行决定输出分辨率。
- 支持 fill、contain、cover、none 和 scale-down，默认 fill、居中。在内容区内适配，扣除边框和内边距。Ruvis 分别取整物理边缘，渲染器填满已适配的目标即可。重复适配可能产生一像素误差。
- 每个同时挂载的实例使用独立来源。支持布尔 ref 条件选择，如 `:source="enabled ? preview : null"`。null 解绑，v-show 临时隐藏，v-if 移除。绑定期间不要释放来源。
- `SurfaceSource::window` 的闭包在工作线程执行。收到 Some 时使用目标子窗口启动呈现并及时返回。收到 None 时先停止呈现并释放窗口资源再返回。外部进程的错误与退出由适配器管理。克隆目标不会延长窗口寿命。脚本无需持有原生窗口句柄。
- `target.layout()` 提供逻辑内容框、适配框、裁剪框、倍率、可见性、固有尺寸、物理目标矩形及局部裁剪区域。`host_to_source` 与 `source_to_host` 对可见区域外的位置返回 None。脚本可选用 div 或 surface 的 `ResizeObserver` 观察逻辑边框盒。自动布局不依赖脚本回调。

## 范围与验收

Windows 桌面需要 Ruvis 的 surface-hwnd v1，离线几何需要 surface-layout v1。CLI 与 Cargo 应使用相同的支持版本。原生子窗口有独立层叠和输入规则。窗口源挂载和样式变化时会检查自身及祖先的透明度、变换或圆角，遇到不支持的组合会报错。需要叠加 UI 时选择位图源。离线截图不包含外部画面。
