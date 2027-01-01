# 图片与资源加载

[English](images.md) · [Cargo 构建](cargo-apps.zh-CN.md) · [可运行示例](../examples/images/Rust.rv)

## 加载与事件

1. **Ruvue 编译器**校验空元素 `<img>` 并生成有限的资源表。支持 `src="./mark.svg"`、`src="@assets/logo.png"` 和 `:src="source"`。静态文件不存在时编译报错。用 `alt` 或 `:alt` 提供图片名称，省略或留空表示装饰图片。
2. **Ruvue 运行时**为有图片的场景按需启动一个工作线程，界面提交请求后继续绘制。请求和结果队列各容纳两项。并发请求共享任务，换源、卸载或组件实例更新后丢弃过期结果。解码完成后更新画面并派发 `@load`，动态资源缺失、加载器不可用或数据无效时派发 `@error`。加载器通过取消标志主动中止当前传输时仅派发 `@abort`。三个事件支持捕获和目标监听，不冒泡且不可取消。可用 `@load="loaded($event.target.id)"` 读取图片元素 ID。换源后丢弃过期结果，不合成 `abort`。标准事件路由需要支持事件接口的 Ruvis 宿主。离线检查等待加载与事件处理，每次接收限时 15 秒，最多 64 轮。
3. **Ruvis** 解码 PNG、JPEG、WebP、SVG，负责固有尺寸、布局与绘制。单边指定尺寸时按比例推导另一边，并遵守布局约束。可用 `width="80px"` 或样式类。默认居中，`object-fit` 支持 fill（默认）、contain、cover、none、scale-down，`object-position` 支持关键字与百分比。支持背景、边框、透明度和统一圆角。百分比圆角按短边计算，长方形设置 50% 得到胶囊形。绝对定位图片需要设置定位祖先。
4. **Rufluent** 用 Rust 实现 `RImage` 和 `RAvatar` 组件。

## 资源归属与加载

相对路径以声明文件为基准，静态文件不可越出所属包。`@assets/` 使用所属包配置的资源目录。直接通过属性透传给 `:src` 时保留调用方来源，重新计算的字符串归计算它的组件。动态查找覆盖组件同目录、资源目录、源码和自定义别名目录，以及直接依赖公开的图片。参见[统一资源解析](stylesheets.zh-CN.md#统一资源解析)。动态嵌套资源建议用 `@assets/`。新增资源后重新构建。

内嵌模式读取编译进程序的数据，CLI 复制模式读取打包文件。Cargo 原生构建支持内嵌或外部模式，外部资源将包内键交给加载器。不可变资源使用 32 MiB 位图 LRU 和 SVG 弱引用，活动图片与解码内存单独计算。超过 32 MiB 的输入在解码前被拒绝。相同 URL 共享进行中的任务。

在 Cargo 应用的 `run()` 前调用一次 `ruvue::set_image_loader`，见[注册示例](images.md#application-image-loader)。HTTP(S)、自定义 URL 和外部包键均要求应用注册 ImageLoader 或 ResourceProvider。框架不联网。未注册或加载失败时图片报错，无回退。复制或内嵌的包内图片无需注册。加载器在工作线程同步执行，慢请求会延迟后续图片。应用负责限制协议、来源、读取大小、超时和重定向。过期任务的结果会被丢弃，已有的 `load` 调用不会被强制中断，可实现 `load_cancellable` 主动响应取消。

## 共享展示资源

启动前调用一次 `ruvue::resources::set_resource_provider`，与单独注册图片加载器互斥。应用按 `ResourceKind` 授权规范化 URL 或外部包键，读取时限制字节数并响应取消。图片上限 32 MiB，字体上限 16 MiB。

`<img>` 与 div 上的单层 `background-image: url(...)` 可共享在途任务。背景要求 `background-size: cover` 和 `background-repeat: no-repeat`。只有本地打包图片使用持久解码缓存。背景失败时清空并输出诊断，不派发图片元素事件。

`resources::font_face(family, source, manifest, &cancel)` 同步获取字体字节。可能阻塞的读取请放在应用工作线程。含字体的生成宿主内可传入 `ruvue_font_asset` 查询本包字体及直接依赖公开别名。只使用外部 URL 时传入 `|_| None`。返回后单独向文档注册。异步任务与 CSS `@font-face` 见[文档字体](web-api.zh-CN.md#文档字体)。
