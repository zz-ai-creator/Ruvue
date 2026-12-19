# M29.0 Rust-first 能力基线

[路线图](m29-declarative.zh-CN.md) · [锁定版本 UI 声明索引](m29-ruvis-ui.md)。使用 `python tools/ruvis-inventory.py <锁定 Ruvis 仓库>` 复查。索引按源码去重，含条件编译和内部模块中的公开声明，不按函数名推断已支持或统计百分比。桌面和平台后端按职责分组，未对每个 API 实窗验收。

|Ruvis 领域|Ruvue 入口与状态|处置|
|---|---|---|
|Scene、Visual、样式、flow、composition|window/div、CSS 布局、裁剪、混合、变换为子集|默认布局与源标签分开，样式缺口交 CSS UI|
|text、runs、lcd、selection|text/span/p/br/h1～6/a，行内识别受限|M29.2 补强调字重。相对字号、字体回退与编辑排版另验|
|input、route、devices、edit、forms|button、label、form、switch、input 四类型、textarea、角色与事件均部分覆盖|Rust select/option、progress 为本批实证缺口。数值编辑、输入设备和通用表单行为留 M29.4|
|可访问性、原生角色|navigation、list、listitem、heading、link、alert、spinbutton、dialog 等可由标签或 role 表达|角色不等同完整控件。nav 优先，缺语义的地标不伪造|
|grid、rows、regions、resize|循环、定位、CSS 尺寸，表格角色缺声明式表格算法|表格、分隔拖动另评，空间索引不设标签|
|scroll|overflow 和滚动属性，Tab 和裁剪需组合验证|显式视口另验，窗口化仍暂停|
|popup|dialog、popover、hint、菜单角色|复用定位、焦点和关闭策略，组合交互另验|
|clock、任务与动画|Rust 任务、计时器及 CSS 过渡子集|生命周期走 API，视觉过渡交 CSS|
|图片、vector、resources|img、svg 与资源加载子集|保留专用矢量内容，不当作任意 HTML|
|canvas、drawing、primitives|canvas、drawing 脚本绑定已部分接入|M29.5 验证命中、资源和设备恢复|
|surface、texture_surface|surface 外部 Window、Bitmap、Texture 路径|保留类型边界，Rust 直接来源待验|
|backend、gpu、paint、coverage、桌面窗口和系统服务|宿主、平台 API、诊断与渲染后端|不映射为标签。硬件、剪贴板和窗口管理分别验证|

## 起点

M27 CLI 的 29 个注册标签为 window、switch、div、button、text、input、textarea、label、dialog、svg、surface、img、span、p、br、hr、h1～6、a、form、select、option、progress、canvas、drawing。`context` 纯 Rust 最小样例中 progress 报不可用，静态 select 的 v-model 报 Unsupported Rust model target，普通 TS 两例可接受。div role=navigation 和 role=progressbar 通过，nav 与 strong 不通过。普通 strong 与混排 strong 走不同报错路径。range、number、color、search、date 无专用输入类型。基线仅代表编译前端。
