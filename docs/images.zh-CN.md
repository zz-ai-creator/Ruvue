# 图片与资源加载

[English](images.md) · [Cargo 构建](cargo-apps.zh-CN.md) · [可运行示例](../examples/images/App.rv)

## 加载与事件

1. **Ruvue 编译器**校验空元素 `<img>` 并生成有限的资源表。支持 `src="./mark.svg"`、`src="@assets/logo.png"` 和 `:src="source"`。静态文件不存在时编译报错。用 `alt` 或 `:alt` 提供图片名称，省略或留空表示装饰图片。
2. **Ruvue 运行时**为有图片的场景按需启动一个工作线程，界面提交请求后继续绘制。请求和结果队列各容纳两项。并发请求共享任务，换源、卸载或组件实例更新后丢弃过期结果。解码完成后更新画面并派发 `@load`，动态资源缺失、加载器不可用或数据无效时派发 `@error`。加载器通过取消标志主动中止当前传输时仅派发 `@abort`。三个事件支持捕获和目标监听，不冒泡且不可取消。可用 `@load="loaded($event.target.id)"` 读取图片元素 ID。换源后丢弃过期结果，不合成 `abort`。标准事件路由需要支持事件接口的 Ruvis 宿主。离线检查等待加载与事件处理，每次接收限时 15 秒，最多 64 轮。
3. **Ruvis** 解码 PNG、JPEG、WebP、SVG，负责固有尺寸、布局与绘制。单边指定尺寸时按比例推导另一边，并遵守布局约束。可用 `width="80px"` 或样式类。默认居中，`object-fit` 支持 fill（默认）、contain、cover、none、scale-down，`object-position` 支持关键字与百分比。支持背景、边框、透明度和统一圆角。百分比圆角按短边计算，长方形设置 50% 得到胶囊形。绝对定位图片需要设置定位祖先。
4. **Rufluent** 用 Rust 实现 `RImage` 和 `RAvatar` 组件。要单独验证 Ruvue 的图片加载行为，可运行[图片示例](../examples/images/smoke.json)对应的 `ruvue test examples/images/App.rv --scenario examples/images/smoke.json --engine quickjs`，再切换到 `v8` 复测。

## 资源归属与加载

相对路径以声明文件为基准，静态文件不可越出所属包。`@assets/` 使用所属包配置的资源目录。直接通过属性透传给 `:src` 时保留调用方来源，重新计算的字符串归计算它的组件。动态查找覆盖组件同目录、资源目录、源码和自定义别名目录，以及直接依赖公开的图片。参见[统一资源解析](stylesheets.zh-CN.md#统一资源解析)。动态嵌套资源建议用 `@assets/`。新增资源后重新构建。

内嵌模式读取编译进程序的数据，CLI 复制模式读取打包文件。Cargo 原生构建支持内嵌或外部模式，外部资源将包内键交给加载器。不可变资源使用 32 MiB 位图 LRU 和 SVG 弱引用，活动图片与解码内存单独计算。超过 32 MiB 的输入在解码前被拒绝。相同 URL 共享进行中的任务。

在 Cargo 应用的 `ruvue::run!()` 前调用一次 `ruvue::set_image_loader`，见[注册示例](images.md#optional-transport)。自定义加载器优先，即使失败也不会回退到内置网络客户端。加载器在工作线程同步执行，慢请求会延迟后续图片。应用负责限制协议、来源、读取大小、超时和重定向。过期任务的结果会被丢弃，已有的 `load` 调用不会被强制中断，可实现 `load_cancellable` 主动响应取消。

## 网络图片

默认关闭。在 Cargo 的 `ruvue` 依赖中追加 `"network-images"` 特性，或执行 `ruvue run App.rv --network-images`。build、preview、tree、render 和 test 使用相同开关。静态 src 和动态 :src 均可用。

内置加载器接受 HTTP/HTTPS 的 200 响应，上限 32 MiB，检查媒体类型并解码 PNG、JPEG、WebP 和 SVG。连接超时 4 秒，总时限 10 秒，最多重定向 5 次，禁止 URL 凭据及 HTTPS 降级。只传入可信地址。需要限制来源或访问内网时，请使用自定义加载器控制。

每个工作线程最多缓存 128 项、32 MiB 的成功解码响应原始数据。仅按明确的 max-age 缓存，扣除 Age 后最长 5 分钟。重定向、private、no-store、no-cache、Vary、Set-Cookie 和 Pragma 均跳过缓存。最后一个引用消失时取消内置下载，过期结果不触发事件。失败触发 `@error`，tree 中可见的失败图片带有 `imageError`。

执行 `cargo build -p ruvue-cli` 和 `python tools/network-images.py` 可通过 OpenSSL 和双引擎运行本地回环测试，临时证书仅供测试客户端使用。
