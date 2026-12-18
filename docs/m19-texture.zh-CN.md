# M19 P2 · 可选 GPU 纹理呈现

[English](m19-texture.md) · [M19](m19.zh-CN.md)

P2-1 已在 Intel 和 NVIDIA 上通过单槽离屏 D3D11 原型验证。P2-2 已用模拟同步后端实现并验证 v1 协议。Windows 桌面宿主可选用 D3D11 导入器。跨平台默认路径不变。

## 使用纹理

参见[视图](../examples/texture/App.ruvue)和 [Rust 生产者](../examples/texture/preview.rs)。示例上传一张 CPU 测试图来演示共享。已经在 CPU 内存中的内容通常适合位图。GPU 渲染器应直接导出已有的兼容资源。

将 `RUVIS_PATH` 指向支持 `texture-d3d11` 的源码目录，`RUVUE_ANGLE_DIR` 指向包含配套 libEGL.dll 和 libGLESv2.dll 的可信目录。该模式使用编译宿主。缓存区分特性、渲染器和仅检查几何的构建。

```sh
ruvue build examples/texture/App.ruvue --renderer gles --texture-d3d11 --engine quickjs
ruvue run examples/texture/App.ruvue --renderer gles --texture-d3d11 --engine v8
ruvue tree examples/texture/App.ruvue --texture-d3d11 --json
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

将 Ruvis 声明为可选的直接依赖，**必须与 Ruvue 使用同一来源**。当前锁定的 P1 版本没有导入器。本地联编时，直接依赖和 Ruvis Git 源的 Cargo patch 都指向同一份支持纹理的 crate。运行 `cargo tree -d` 排查重复的 Ruvis 包。软件和非 Windows 目标不要启用该特性。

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
- Windows 软件后端、缺少扩展、显卡不匹配、设备回退和离线渲染均不可消费首版纹理。仍可检查几何信息并报告像素不可用。严格截图明确失败。应用可以另行提供 P1 源，禁止静默回读或将空白截图判为成功。
- Linux 候选为 DMA-BUF 平面、DRM 格式与修饰符、显式同步文件。macOS 候选为 IOSurface 支持的 Metal 纹理和共享事件。两者都需要对应的 Ruvis 合成后端和独立实机验收。其他平台暂不承诺。GL 编号和 wgpu 纹理不可直接当作跨平台句柄。

## D3D11 适配器

1. **挂载协商**。Rust 工厂同步返回源和弱引用生产端，沿用位图模式。宿主就绪后异步告知可用性、显卡 LUID、限制、格式和设备代次。分别报告编译能力与运行时支持。应用不接触宿主设备和即时上下文。
2. **按槽注册**。每个槽位接收一份具有所有权的匿名 NT 共享句柄副本，使用 ANGLE 设备调用 OpenSharedResource1，核对实际资源与描述。首版仅接收单采样、单层、单级、左上原点、sRGB 编码、直通透明度的 RGBA8_UNORM，按 P1 规则仅处理一次透明度。要求 NT 共享与键控互斥标志。校验设备尺寸上限和防溢出的字节预算。每源最多三个槽位，含正在退出的槽位。拒绝其他格式、MSAA、YUV、HDR、跨进程及跨显卡输入。句柄仅在原生 Rust 侧流转。
3. **移交所有权**。生产者取得键 0，写入后释放到键 1，再提交代次、槽位和严格递增的帧号。提交时转移该帧的使用权。接受前被拒绝由生产者清理，接受后由消费者保证唯一终态。只保留一帧待呈现，合并唤醒，在槽位上限内记录并回收被替换帧。禁止覆盖忙碌槽位。
4. **非阻塞消费**。渲染线程调用 AcquireSync(1, 0)。超时保留上一张私有画面，限次调度重试，禁止忙等。成功后复制到兼容私有存储，按互操作协议保证命令顺序和提交，再 ReleaseSync(0)。跳过的帧也必须取得并归还互斥权。生产者必须重新成功取得键才能复用，回调本身不足以证明安全。释放失败、互斥失效或超过期限时废弃槽位，不发可复用通知。原型必须验证 GPU 执行顺序。
5. **合成与退出**。通过 ANGLE 的 D3D 纹理 EGL 图像路径在内部采样私有存储。验证设备查询、图像创建、采样、方向、透明度和上下文所有权。保留适配、定位、固有尺寸、DPI、变换、裁剪、重叠、透明度和 UI 覆盖。隐藏时回收待处理帧。卸载停止接收并在所属线程释放资源。需要重建存储的尺寸变化、重新挂载和设备丢失开启新代次，拒绝旧写入端并要求重新注册，不重放失效对象。
6. **诊断**。报告不可用、不兼容、繁忙、过期、设备丢失和已关闭状态，以及后端、尺寸、代次、接受、替换、复制、废弃和超时数量。区分复制完成与实际显示。日志和快照不包含原始句柄。

## 实施顺序与验收

| 阶段 | 负责方 | 通过条件 |
|---|---|---|
| P2-1 | Ruvis | 独立实机原型。在 Intel 和 NVIDIA 获取 ANGLE 设备，打开共享槽位，验证键控交接、私有复制和 EGL 采样，确认无硬件回退。互操作或所有权未证实时暂停后续接入。 |
| P2-2 | Ruvue、Ruvis | 原型通过后冻结版本化契约。模拟拒绝、旧代次、满载、丢帧、超时、退出和设备丢失，逐帧核对归还结果。 |
| P2-3 | Ruvis | 实现导入器和合成。对照 P1 验证非对称色块与透明度、五种适配、裁剪、覆盖和变换，覆盖 1×、1.25×、2×，保留原始差异。 |
| P2-4 | Ruvue | 接入 Cargo、CLI、生成宿主、生命周期、重绘与诊断。覆盖默认、仅 GLES、显式启用、不可用及非 Windows 构建，核对默认依赖树并回归 P0/P1。 |
| P2-5 | 联合验收 | QuickJS 和 V8 使用相同编辑器内容，负载下缩放、隐藏、重挂和关闭，验证错误显卡、生产者停滞及设备重建。编辑和持久化保留在应用层。 |
| P2-6 | 联合性能 | 同一 GPU 生产者在 Release 下比较 P1 回读上传与 P2 私有复制。1080p 和 4K，每块显卡各交替五轮。记录提交至呈现返回的 P50/P95、CPU、GPU 时间、复制量、丢帧及十分钟内存与句柄趋势。验证回读不计入计时。要求资源有界、UI 不等待生产者锁、实时路径无 CPU 像素传输和静默回退。扩大支持前公布实测取舍。 |

## Windows 验收

硬件测试覆盖显卡身份、描述不符、同步停滞、上下文重建及归还后覆写共享源。两个适配器在 1×、2× 下的五种适配模式及平移样本均与位图完全一致。1.25× 下 20 组中有 8 组差异，最大通道差 1。另测 23° 旋转叠加组透明度、圆角裁剪和覆盖层，1×、1.25×、2× 下最大通道差分别为 19、17、7。不同重采样路径仍有差异。

桌面编辑器覆盖 QuickJS、V8、尺寸调整、显隐、重挂、保存、重载和退出。同一传输模式下两个引擎的画布一致。系统缩放 125% 时，两种传输模式初始画面 422 × 757 画布采样区有 451 个不同像素，最大通道差 1。编辑器生成 CPU 帧，纹理模式需要上传。评估传输成本应使用下面独立的 GPU 生产者。

### Release 性能对照

使用 Ruvis 的 `tools/texture-bench`。输入为 GPU 生成的 RGBA8 纹理，两条路径都呈现至 **960 × 540** 的 ANGLE 视口。P1 回读源图再上传适配后的视口，P2 在 GPU 内复制一次源图。1080p、4K 每帧源图分别为 8,294,400 和 33,177,600 字节。计时关闭验证回读，另行验证的 8 对画面逐字节一致。

表中每项为 P1 → P2，单位为毫秒/帧，取五轮交替运行的中位数。每轮先预热 20 帧，再测量 100 次串行交接。4,000 次全部返回，未发生软件回退。延迟从生产者释放到呈现后的宿主回调，不计屏幕扫描输出。CPU 为进程时间，GPU 为进程各节点运行时间之和，可能存在并行。原生基准不含脚本和编辑器工作。

| 适配器 | 输入 | P50 | P95 | CPU | GPU |
|---|---|---:|---:|---:|---:|
| Intel UHD | 1080p | 26.196 → 6.732 | 28.120 → 7.233 | 24.063 → 0.625 | 3.105 → 3.642 |
| Intel UHD | 4K | 38.063 → 6.698 | 45.000 → 7.808 | 32.500 → 0.938 | 6.853 → 4.422 |
| RTX 3060 Laptop | 1080p | 25.087 → 6.787 | 26.782 → 7.305 | 25.938 → 0.625 | 1.739 → 0.338 |
| RTX 3060 Laptop | 4K | 37.151 → 6.734 | 43.119 → 7.503 | 38.594 → 0.625 | 5.531 → 0.457 |

已有兼容 GPU 画面且回读成本较高时，优先选用 P2。Intel 1080p 的 GPU 用时有所增加，但 CPU 时间与交接延迟明显降低。该结果不能推断无帧率上限的吞吐量、4K 显示性能或异步丢帧率。

另用同一计时程序在两块显卡上并行持续呈现 4K 输入十分钟。第 60 至 606 秒，Intel 进程私有内存由 133.98 增至 135.70 MiB，NVIDIA 由 150.35 增至 155.94 MiB。句柄分别由 387 降至 383、664 降至 648。两个进程正常退出。该观察不能排除更长时间的缓慢内存增长。

## 协议参考

[DXGI shared handles](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_2/nf-dxgi1_2-idxgiresource1-createsharedhandle) · [DXGI keyed mutex](https://learn.microsoft.com/en-us/windows/win32/api/dxgi/nf-dxgi-idxgikeyedmutex-acquiresync) · [ANGLE D3D texture client buffer](https://chromium.googlesource.com/angle/angle/+/main/extensions/EGL_ANGLE_d3d_texture_client_buffer.txt) · [Metal IOSurface](https://developer.apple.com/documentation/metal/mtldevice/maketexture%28descriptor:iosurface:plane:%29) · [Linux DMA-BUF](https://docs.kernel.org/driver-api/dma-buf.html) · [Metal shared events](https://developer.apple.com/documentation/metal/mtlsharedevent) · [D3D11 OpenSharedResource1](https://learn.microsoft.com/en-us/windows/win32/api/d3d11_1/nf-d3d11_1-id3d11device1-opensharedresource1)
