# 原生渲染区域与布局

[English](surface.md) · [Window](../examples/surface/App.rv) · [Bitmap](../examples/bitmap/App.rv) · [Remount](../examples/bitmap-toggle/App.rv)

## Rust 组件接入

在 Rust 状态中持有 `SurfaceSource`，用空元素 `<surface :source="picture" />` 绑定字段。也可以按条件选择两个来源。编译器检查字段类型，宿主通过当前会话的 GraphicsPort 解析来源。模板不持有指针或窗口句柄。

```vue
<script lang="rust">
use ruvue_runtime::surface::SurfaceSource;
use ruvue_runtime::surface::BitmapWriter;
struct State {picture:SurfaceSource,writer:BitmapWriter,visible:bool}
fn init()->State {
 let (picture,writer)=SurfaceSource::bitmap();
 writer.submit(64,36,[16,128,192,255].repeat(64*36)).unwrap();
 State{picture,writer,visible:true}
}
impl State {
 fn replace(&mut self){self.writer.submit(32,32,[255,0,0,128].repeat(32*32)).unwrap();}
 fn toggle(&mut self){self.visible=!self.visible;}
}
</script>

<template>
  <window title="Bitmap output" width="320px" height="240px" class="page">
    <div class="stage">
      <surface v-if="visible" :source="picture" class="picture" />
      <div class="overlay" />
    </div>
    <div class="bar">
      <button @click="replace()">Publish</button>
      <button @click="toggle()">Toggle</button>
    </div>
  </window>
</template>
```

- writer 接收从上到下、紧密排列、非预乘 Alpha 的 RGBA8。宽高均为正数，总计不超过 3200 万像素，每像素四字节。错误帧不会覆盖上一帧。
- 每个来源保留最新一帧。首次待处理时唤醒宿主，后续提交只替换待显示帧。Ruvis 接管提交的 Vec 并分块预乘，来源与渲染端共享位图句柄，重挂时可复用。建议按帧大小预留容量。处理中的帧与合成图像可能同时存在，队列深度有限，不保证逐帧显示或全程零拷贝。
- writer 可克隆到后台线程。桌面在重绘前读取，无需 轮询或更新响应式状态。离线命令在绘制时读取。生产线程的停止由应用负责。
- writer 不延长来源寿命。解绑停止通知，来源存活时重挂可显示最新帧。来源释放后提交返回错误。一个来源同时仅绑定一个元素。
- 默认使用帧尺寸作为固有尺寸。Rust 提示和元素宽高可覆盖。几何坐标换算不检测逐像素透明度或圆角命中。

## 原生窗口接入

用 `SurfaceSource::window` 创建窗口源，在初始化时存入状态。

```css
.stage {
    flex: 1;
    min-width: 0;
    min-height: 0;
    object-fit: contain;
    object-position: center;
}
```

- 使用 CSS 确定展示区域。Rust 可通过 `.with_intrinsic_size(1920, 1080)` 提供固有尺寸。成对的正数 width 和 height 属性可覆盖固有尺寸，支持绑定数值字段。未提供固有尺寸时跟随内容区。渲染器自行决定输出分辨率。
- 支持 fill、contain、cover、none 和 scale-down，默认 fill、居中。在内容区内适配，扣除边框和内边距。Ruvis 分别取整物理边缘，渲染器填满已适配的目标即可。重复适配可能产生一像素误差。
- 每个同时挂载的实例使用独立来源。支持布尔 ref 条件选择，如 `:source="enabled ? preview : null"`。null 解绑，v-show 临时隐藏，v-if 移除。绑定期间不要释放来源。
- `SurfaceSource::window` 的闭包在工作线程执行。收到 Some 时使用目标子窗口启动呈现并及时返回。收到 None 时先停止呈现并释放窗口资源再返回。外部进程的错误与退出由适配器管理。克隆目标不会延长窗口寿命。
- `target.layout()` 提供逻辑内容框、适配框、裁剪框、倍率、可见性、固有尺寸、物理目标矩形及局部裁剪区域。`host_to_source` 与 `source_to_host` 对可见区域外的位置返回 None。组件可使用 div 或 surface 的 `observe(app::ObservationKind::BorderBox)` 观察逻辑边框盒。自动布局不依赖观察器回调。

## 范围与验收

Windows 桌面需要 Ruvis 的 surface-hwnd v1，离线几何需要 surface-layout v1。CLI 与 Cargo 应使用相同的支持版本。原生子窗口有独立层叠和输入规则。窗口源挂载和样式变化时会检查自身及祖先的透明度、变换或圆角，遇到不支持的组合会报错。需要叠加 UI 时选择位图源。离线截图不包含外部画面。
