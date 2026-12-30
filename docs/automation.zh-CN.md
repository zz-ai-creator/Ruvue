# Ruvis 场景协议 v1

[English](automation.md) · 简体中文 · [命令行](cli.zh-CN.md)

在仓库根目录运行，Ruvis 开发版需提供按键路由、可访问值、焦点环、编辑器字体、布局内边距、悬停目标与锚定弹层接口。将 quickjs 换成 v8 可验证另一引擎。[示例](../crates/ruvue-backend-ruvis/examples/Automation.rv) 在同一个预览进程内执行输入、组件事件跟踪和断言。

```sh
ruvue capabilities --backend ruvis --json
ruvue test crates/ruvue-backend-ruvis/examples/Automation.rv --backend ruvis --engine quickjs --scenario crates/ruvue-backend-ruvis/examples/automation.json --json
```

```json
{
  "version": 1,
  "steps": [
    {"focus":"User name"},
    {"type":"Ada"},
    {"assertValue":{"label":"User name","value":"Ada"}},
    {"assertEvents":[{"name":"update:modelValue","args":["Ada"]}]},
    {"inspect":"Save"},
    {"tree":true}
  ]
}
```

使用 `{"tree":true}` 读取当前帧，不发送输入，也不推进时钟。该步骤返回 `width`、`height`、`scale` 和与 tree 命令相同的 `elements` 数组。无名元素或重名控件可按类型、ID 和位置筛选。快照来自绘制场景，省略 `display:none` 的盒。

## 发现与执行

从 capabilities 或 context 的 `scenario.examples` 读取每种动作的参数示例。每步仅包含一个动作。传入非空数组或上面的版本化对象。成功返回 version、steps 和 events。首个失败动作会停止执行，返回非零退出码、此前结果、失败步骤和带有从 1 开始的步骤编号的 RV9401 诊断。语法和启动错误可能发生在第一步之前。

## 输入

- key 表示一次完整按键。keyDown 与 keyUp 使用相同字符串配对。Shift、Control、Meta、Alt 可跨步骤按住。Tab 与 Shift+Tab 正反向切换焦点。focus 接受控件名称，blur 接受 true。Escape 取消预编辑或关闭原生弹层。方向键交由原生处理器、滚动区域、编辑器和已打开的弹层处理。闭合控件未绑定方向键时，值可以保持不变。未绑定的 Alt 组合键报错。
- click、hover、press、release 使用标签。pointerMove、pointerDown、pointerUp、clickAt、doubleClick 接受逻辑坐标 [x,y]。drag 接受点数组。wheel 使用 at、deltaY 和可选的 deltaX。advanceMs 用于推进模拟时间。计时器与高度过渡共享累积预览时钟。可推进到中间时刻检查移动边缘，或推进到动画结束再比较最终布局。
- 在运行中的测试里用 `{"setMotion":"reduce"}` 或 `{"setMotion":"no-preference"}` 更改动态偏好。该操作在当前虚拟时刻刷新相关样式。另用 `advanceMs` 采样后续帧。
- type 模拟键入一段文本，连续键入可合并为一次撤销。剪切、粘贴及每次 IME 提交各自独立。select 接受 [start,end]，位置按 Unicode 标量计数，范围 0 至 10000，不能拆分字素。Control 或 Meta 配合 A/C/X/V/Z/Y 可全选、复制、剪切、粘贴、撤销或重做。Shift+Control+Z 也可重做。场景独享剪贴板，clipboard 设置文本，assertClipboard 比较文本。
- ime 每次传入 `{"preedit":"ni"}`、`{"cancel":true}` 或 `{"commit":"你"}` 之一。assertComposition 比较预编辑时完整显示的文字，未组合时使用 null。真实候选窗位置和系统剪贴板集成需要桌面测试。
- 支持 `composition-focus-transfer` 时，显式聚焦另一个可聚焦控件会提交普通编辑框的预编辑文本。先触发 compositionend，若文本改变再发 change，随后触发 blur。即时文本 v-model 还会在 compositionend 后派发 input。显式取消、指针默认行为和 Tab 仍各自处理。

## 观察与断言

用 `{"assertDataAttribute":{"id":"editor","name":"data-state","value":"saved"}}`
检查监听器写入元素的值，无需在界面上显示日志。id 必须唯一匹配一个已挂载的元素。
属性名忽略 ASCII 大小写，字符串值须完全一致，空字符串也参与比较。
要求属性不存在时使用 JSON `null`。

- inspect 通过唯一标签查询 bounds、layoutBounds、style、semantics、selection 和 text。bounds 是像素对齐后换算的逻辑框，layoutBounds 与 tree 一致，保留变换和像素取整前的逻辑坐标。优先使用显式控件名称。assertFocused 接受名称或 null。标签与控件同名时，inspect 和 assertFocused 均可用 `{"label":"Summary","role":"TextInput"}` 限定角色。角色取 semantics.role 的精确值，同名同角色仍报歧义。assertVisible、assertHidden、assertDisabled 使用标签。
- 使用 label 搭配预期字段。assertBounds 支持 x、y、width、height 和可选逻辑容差 tolerance。assertStyle 支持 width、height、background、color、fontSize、fontWeight、borderRadius。assertSemantics 支持 name、role、focused、focusVisible、disabled、hover、pressed、checked、expanded、hasPopup、controls、selected、value、valueMin、valueMax、valueNow。assertValue 使用 value。assertSelection 支持 text、caret、composing、display。仅提供适用字段。几何默认容差为 0.51 物理像素。样式反映布局和绘制属性，最终合成像素需另行验证。
- assertSemantics 可检查 readOnly、placeholder 和 invalid，assertStyle 可检查 placeholderColor。参见[输入框场景](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/fields.json)。
- 用 `tree` 或 `assertSemantics` 检查字段关联。`elementId` 对应模板的 `id`，`tree.id` 的数值标识已挂载的实例。标签的 `labelFor` 对应声明的 `for`。`labelledBy` 和 `describedBy` 分别列出 `aria-labelledby` 和 `aria-describedby` 中已挂载的 ID，按引用顺序去重，以空格分隔。列表为空时返回 `null`。引用目标的文本发生变化或目标卸载时，渲染器重新计算 `description`。无描述时返回 `null`。
- 输入框依次从 `aria-labelledby`、`aria-label` 和关联标签获取第一个非空名称。标签与关联控件同名时，检查操作选取控件，其他可见名称冲突仍会报告歧义。输入框的裸属性 `required`、值为真的 `:required` 绑定或 `aria-required="true"` 都会将语义字段 `required` 设为真。应用自行处理校验。参见[字段关联场景](../crates/ruvue-backend-ruvis/tests/fixtures/key-route/field-refs.json)。
- assertEvents 按顺序比较从启动或 clearEvents:true 起的全部事件。可传名称或带 name 的对象，可选 args、site、key、sequence。assertEventCount 使用 name 和 count。记录的是组件发出的事件与模型更新，包括没有监听者的事件。原始输入动作不计入，监听函数的副作用需单独验证。清空后序号继续递增。两次发布间超过 256 条导致记录丢失时，测试报错。
- 模板含密码框时，测试工具在整个文档的事件记录里隐藏参数值和行键，同页普通控件也适用。透传事件保留类型。场景文件和应用自行显示的内容仍可能包含明文，请使用合成输入。
- screenshot 保存 PNG。assertImage 的 baseline 要求物理尺寸相同。tolerance 为每通道 0 至 255 的容差，maxDiffPixels 为非负差异像素预算，默认均为零。任一通道超过容差即计一个差异像素。可指定尚不存在的 diff 路径生成黑底洋红差异图。成功结果或失败步骤的 comparison 提供 diffPixels 和 maxDelta。相对路径基于工作目录。基准图应独立采集。
