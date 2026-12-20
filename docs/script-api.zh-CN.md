# Web API 与原生扩展

使用 `ruvue api --json` 或 `ruvue api querySelector --json` 查看能力级别。绑定声明由 [CLI 清单](reference/capabilities.json) 生成到 [ruvue.d.ts](../types/ruvue.d.ts)。纯 Rust 无需 VM。JS 和 TS 从 `ruvue/host` 显式导入 document 和 getComputedStyle。

| Rust | JS / TS | 结果与边界 |
|---|---|---|
| tasks.host().document() | document | 当前窗口的 Live 挂载树 |
| get_element_by_id | getElementById | 精确匹配，树序首项，缺失时 None / null |
| query_selector、query_selector_all | querySelector、querySelectorAll | 静态结果，树序去重，元素查询排除自身 |
| matches、closest、parent_element | matches、closest、parentElement | closest 包含自身，按需上溯 |
| instance、is_connected | token、isConnected | 重排保持身份，卸载失效，重新挂载分配新身份。同一组件作用域内按实例复用脚本对象 |
| get_bounding_client_rect | getBoundingClientRect | 最近布局的视口逻辑像素，变换前，可空，不强制重排 |
| focus、active_element | focus、activeElement | UI 线程执行后返回布尔值，焦点从 Scene 读取 |
| scroll_to、scroll_by、scroll_into_view | scrollTo、scrollBy、scrollIntoView | 逻辑像素，位置用 scrollLeft 和 scrollTop，祖先显示限纵向 |
| set_selection_range、selection、select | setSelectionRange、selectionStart / End、select | UTF-16，密码输入限制读取 |
| selected_text、insert_text、undo | selectedText、insertText、undo | 编辑器扩展 |
| class_list、computed_style | classList、getComputedStyle | 只读列表与 opacity、zIndex 子集 |
| observe_layout、Tasks::watch_layout | observeLayout、watchLayout | 仅与视口相交，定时轮询，取消用 Tasks::cancel 或返回函数 |
| add_event_listener、remove_event_listener | addEventListener、removeEventListener | Router 真实事件，被动通知 |

选择器支持 ASCII 标签、星号、#id、.class、[id]、空格、子代与逗号，最多 4096 UTF-8 字节。超出子集时 Rust 返回 UnsupportedSelector，JS 抛出 RangeError，诊断 RUVUE-DOM-0012。

工作线程只传实例编号和参数。UI 线程借用 Live 与模板，直接访问 Scene。首次呈现前无可查询节点。队列容量 256，等待 UI 接收的上限为一秒。接收前到期的操作不会执行。接收后等待执行结果，执行时间可能超过一秒。请求失败时两端均返回空结果或 false。通过 Host::take_web_error 或 takeWebError 读取并清除窗口最近一次故障，具体为 queueFull、expired、disconnected、unsupportedEvent 或 listenerLimit。调用完成不保证下一帧已经绘制。

## 事件

需要 Ruvis 0.2.3 提供 raw-input、edit-preview、motion-events 和 activation-preview。当前注册表包缺少这些可选钩子。未提供时，注册返回 None 或 false 并报告 unsupportedEvent。

Rust 用 Kind 和 Options 注册，持有 Subscription，调用 drain 取出通知。显式解绑或释放订阅即停止监听。脚本使用事件名、函数身份和 capture 去重与解绑。支持 once。UI 已触发一次性监听但通知尚未取走时，可以用同一函数重新注册。解绑也会撤销该函数尚未投递的通知。JS 注册和解绑返回布尔值。Rust 每个订阅独立持有身份。两端均为被动通知。Router 决定捕获、目标和冒泡顺序。脚本每 16 毫秒检查一次通知。每窗口最多 256 个注册，保留最近 256 条通知。卸载后清理。通知提供 type、currentTarget、targetId、eventPhase。动态 scroll 与 scrollend 在监听目标上共用原生观察器，无需预先设置模板监听。工作线程无法同步取消默认动作或中断传播，需要同步控制时使用模板修饰符或 Rust UI Router。没有脚本 dispatchEvent。

## 原生能力

桌面窗口、剪贴板、绘图、触摸、虚拟集合、诊断和动画保留独立接口。Rust 使用具名方法，脚本通过元素的 native 调用，票据由 take_result 或 takeResult 消费一次。Drawing 拾取按实例提交，返回 Rust Reply::Pick 或脚本 status 为 pick 的结果，value 包含世界坐标 point 和可空的 shape。定时器使用 Tasks 和 ruvue/timers。[双语教程](guide/script-host.zh-CN.md)包含实际示例。

## 验证

[场景](../tools/host-api.py)覆盖原生、QuickJS、V8。[浏览器对照](../tools/web-contract.py)验证选择器、几何与 Rust Router。[类型检查](../tools/web-api-contract.ts)覆盖正反例。详见[架构与测量](web-api-migration.zh-CN.md)。
