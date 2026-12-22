# 可选 GPU 纹理呈现

[English](texture.md) · [外部帧](surface.zh-CN.md)

Windows 桌面宿主可显式启用 D3D11 导入。默认构建不启用。

## 使用纹理

参见[视图](../examples/texture/App.rv)和 [Rust 生产者](../examples/texture/preview.rs)。示例上传一张 CPU 测试图来演示共享。已经在 CPU 内存中的内容通常适合位图。GPU 渲染器应直接导出已有的兼容资源。

将 `RUVIS_PATH` 指向支持 `texture-d3d11` 的源码目录，`RUVUE_ANGLE_DIR` 指向包含配套 libEGL.dll 和 libGLESv2.dll 的可信目录。该模式使用编译宿主。缓存区分特性、渲染器和仅检查几何的构建。

```sh
ruvue build examples/texture/App.rv --renderer gles --texture-d3d11 --engine quickjs
ruvue run examples/texture/App.rv --renderer gles --texture-d3d11 --engine v8
ruvue tree examples/texture/App.rv --texture-d3d11 --json
```

离线树报告 `texture.pixelsAvailable=false`，不创建设备。渲染和截图测试遇到绑定的纹理会明确失败，避免保存空白画面。构建成功后仍需检查实际注册结果和回执。

Cargo 应用可合并以下配置，运行 `cargo run --features texture-d3d11`。元数据中的 texture 字段为 CLI 选择传输路径，Cargo 构建时要求启用对应应用特性。支持两种模式的应用可省略该字段，需要时使用 CLI 开关。

```toml
[package.metadata.ruvue.renderer]
backend = "gles"
texture = "d3d11"

[features]
gles = ["ruvue/gles"]
texture-d3d11 = ["gles", "ruvue/texture-d3d11", "ruvis/texture-d3d11"]
```

应用与 Ruvue 必须解析到同一个支持纹理的 Ruvis 包。使用 `cargo tree -d` 排查重复依赖。仅在兼容的 Windows 宿主上启用该特性。

`SurfaceSource::texture()` 返回模板源和工作线程端点。工作线程监听 `changes()`，读取 `offer()` 和 `visible()`。通知会合并，新监听器会替换旧监听器，端点关闭后通道断开。将代次、设备、物理尺寸与有所有权的共享句柄传给 `register`。渲染线程验证后返回写入端。用 `visible()` 查看临时隐藏状态，用 `counts()` 查询本次挂载统计。如果隐藏时跳过了最新内容，恢复时使用新序号重新提交。`is_closed()` 为真时退出。UI 线程禁止等待注册结果或帧回执。当前导入器每轴最多 16,384，每槽最多 3,200 万像素，注册总预算 256 MiB。

## v1 协议

分别按需启用 `ruvue-runtime` 和 `ruvis` 的 `texture` 特性。该特性不增加依赖，不选择 GLES，也不增加模板能力。以下契约与后端无关，后文的 D3D11 细节只适用于Windows 导入器。

- 每个源使用独立的 `surface::texture::Host<R>`。挂载时提供带版本的 Offer，包括不透明设备标识、RGBA8 格式、最大尺寸和槽位总字节预算。适配器核实原生属性，在宿主线程注册具有所有权的资源。同一代次各槽尺寸一致，注册失败退还资源。最多注册三个槽位，含已退役的槽位。
- 向生产者提供弱引用 Writer。释放原生所有权后按源提交严格递增的正整数帧号。拒绝时生产者负责清理，接受后返回 Receipt，在源内由代次、槽号和帧号标识。避免在渲染线程阻塞等回执。唤醒回调仅安排调度，不能发生 panic。
- 每次唤醒按序取出待处理帧，将每帧及复制标记交给 `ruvis::texture::Consumer::accept`。下游拒绝时调用 Host::finish 退役。隐藏时将已交付的待处理帧标记为仅回收，新帧也只回收。每次调度通过非阻塞 SyncBackend 尝试一次，重试预算包含首次。每个终态都回传 Host::finish。Copied 表示已提交私有复制并归还所有权，Superseded 表示未复制即归还，Retired 禁止复用。生产者复用前仍需取得原生同步权。
- 卸载或重挂前先关闭消费端。设备丢失时直接退役未结帧，不接触失效设备。宿主卸载时结清未交付帧，在锁外释放注册资源。下一代次重建消费端。适配器负责 GPU 延迟销毁。始终核对接受数等于复制、替换、退役和待处理之和。
- 运行 `cargo test --locked -p ruvue-runtime --features texture --test texture`。缓存好 Cargo 依赖后，对支持 v1 的 Ruvis 源码运行 `python tools/texture-contract.py PATH_TO_RUVIS`。离线联测核对 1,007 份回执，含消费端关闭后拒绝的一帧。宿主接受 1,007 帧，消费端接受 1,006 帧。宿主最终复制 1,001 帧、替换 3 帧、退役 3 帧、待处理 0 帧。此测试只验证所有权和调度。

## 决策

沿用 `<surface :source="preview" />`。Rust 生产者提交最终画面，Ruvue 管理绑定、调度和状态，Ruvis 负责导入、同步与合成。绘制、解码、编辑、输出分辨率和降级策略由应用决定。JS 不接触句柄、指针、像素和同步对象。

首版限定 Windows 同进程、同显卡的 D3D11 与 ANGLE。目标是实时呈现不回读 CPU，允许一次 GPU 内复制到私有纹理，使生产者无需等待后续 UI 重绘。直接采样共享纹理需要持有槽位直到 GPU 完成，会增加丢帧与重新挂载的复杂度，待测量后再评估。独立呈现仍可选择子窗口，CPU 帧或跨平台快照可选择位图。

## 依赖与平台边界

- 应用向两个库转发 `texture-d3d11`。Ruvue 启用协议与 GLES，Ruvis 启用 ruvis-gles 内仅 Windows 可用的导入器。额外 Windows 绑定和 EGL 入口仅在该路径引入。运行时通用协议不引用后端类型。无需强制引入 wgpu、Vulkan SDK、解码器或新的默认 DLL。主动启用时沿用 ANGLE 部署要求。
- 默认关闭，单独启用 GLES 也不启用纹理。Cargo 特性合并仅决定编译能力，使用时还需显式选择 GPU 渲染器并通过运行时探测。标签不切换后端。Cargo 和生成宿主同步传递特性，纳入缓存标识，拒绝不兼容的共享宿主。
- Windows 软件后端、缺少扩展、显卡不匹配、设备回退和离线渲染均不可消费首版纹理。仍可检查几何信息并报告像素不可用。严格截图明确失败。应用可以另行提供 位图 源，禁止静默回读或将空白截图判为成功。
- Linux 候选为 DMA-BUF 平面、DRM 格式与修饰符、显式同步文件。macOS 候选为 IOSurface 支持的 Metal 纹理和共享事件。两者都需要对应的 Ruvis 合成后端和独立实机验收。其他平台暂不承诺。GL 编号和 wgpu 纹理不可直接当作跨平台句柄。

## D3D11 适配器

1. **挂载协商**。Rust 工厂同步返回源和弱引用生产端，沿用位图模式。宿主就绪后异步告知可用性、显卡 LUID、限制、格式和设备代次。分别报告编译能力与运行时支持。应用不接触宿主设备和即时上下文。
2. **按槽注册**。每个槽位接收一份具有所有权的匿名 NT 共享句柄副本，使用 ANGLE 设备调用 OpenSharedResource1，核对实际资源与描述。首版仅接收单采样、单层、单级、左上原点、sRGB 编码、直通透明度的 RGBA8_UNORM，按 位图 规则仅处理一次透明度。要求 NT 共享与键控互斥标志。校验设备尺寸上限和防溢出的字节预算。每源最多三个槽位，含正在退出的槽位。拒绝其他格式、MSAA、YUV、HDR、跨进程及跨显卡输入。句柄仅在原生 Rust 侧流转。
3. **移交所有权**。生产者取得键 0，写入后释放到键 1，再提交代次、槽位和严格递增的帧号。提交时转移该帧的使用权。接受前被拒绝由生产者清理，接受后由消费者保证唯一终态。只保留一帧待呈现，合并唤醒，在槽位上限内记录并回收被替换帧。禁止覆盖忙碌槽位。
4. **非阻塞消费**。渲染线程调用 AcquireSync(1, 0)。超时保留上一张私有画面，限次调度重试，禁止忙等。成功后复制到兼容私有存储，按互操作协议保证命令顺序和提交，再 ReleaseSync(0)。跳过的帧也必须取得并归还互斥权。生产者必须重新成功取得键才能复用，回调本身不足以证明安全。释放失败、互斥失效或超过期限时废弃槽位，不发可复用通知。原型必须验证 GPU 执行顺序。
5. **合成与退出**。通过 ANGLE 的 D3D 纹理 EGL 图像路径在内部采样私有存储。验证设备查询、图像创建、采样、方向、透明度和上下文所有权。保留适配、定位、固有尺寸、DPI、变换、裁剪、重叠、透明度和 UI 覆盖。隐藏时回收待处理帧。卸载停止接收并在所属线程释放资源。需要重建存储的尺寸变化、重新挂载和设备丢失开启新代次，拒绝旧写入端并要求重新注册，不重放失效对象。
6. **诊断**。报告不可用、不兼容、繁忙、过期、设备丢失和已关闭状态，以及后端、尺寸、代次、接受、替换、复制、废弃和超时数量。区分复制完成与实际显示。日志和快照不包含原始句柄。

## 协议参考

[DXGI shared handles](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_2/nf-dxgi1_2-idxgiresource1-createsharedhandle) · [DXGI keyed mutex](https://learn.microsoft.com/en-us/windows/win32/api/dxgi/nf-dxgi-idxgikeyedmutex-acquiresync) · [ANGLE D3D texture client buffer](https://chromium.googlesource.com/angle/angle/+/main/extensions/EGL_ANGLE_d3d_texture_client_buffer.txt) · [Metal IOSurface](https://developer.apple.com/documentation/metal/mtldevice/maketexture%28descriptor:iosurface:plane:%29) · [Linux DMA-BUF](https://docs.kernel.org/driver-api/dma-buf.html) · [Metal shared events](https://developer.apple.com/documentation/metal/mtlsharedevent) · [D3D11 OpenSharedResource1](https://learn.microsoft.com/en-us/windows/win32/api/d3d11_1/nf-d3d11_1-id3d11device1-opensharedresource1)
