# Slint → Ruvue 能力映射矩阵

静态编译契约 [1.0](../static-v1.zh-CN.md) 已冻结。

[English](slint-capabilities.md) · 简体中文

**基线**　2026-12-17 · Slint 1.19.1 · 语言 edition 1.19 · 默认关闭实验特性。适用于 [Ruvue 设计原则](../design.zh-CN.md)和[语言规范草案](../language.zh-CN.md)。本页记录映射与验收范围，版本升级时以锁定的编译器、edition 和样例回归为准。

各能力的状态见[静态编译契约](../static-v1.zh-CN.md)。

**读法**　从 Slint 能力列打开官方参考，从 A 编号打开[编译样例](slint-probes.zh-CN.md)。99 项按语言能力分组，不逐个复制控件属性。阶段是建议的最早验证时间。本地已跑通静态编译链，实际支持范围见 [M1 说明](../m1.zh-CN.md) 和 [M2 说明](../reactivity.zh-CN.md)，补齐范围与冻结条件见[设计文档](../design.zh-CN.md#静态编译边界与冻结条件)，Slint 编译成功不代表 Ruvue 已支持。

| 阶段 | 交付边界 |
| --- | --- |
| M1 | 静态窗口、模板、组件解析、CSS Lite、可读 Slint 输出。无需脚本引擎 |
| M2 | 按静态边界补齐原生 UI 声明、纯绑定、模型与同步事件，已完成验收。脚本显式使用 `.value` |
| M3 | Ruvue 宿主装配选定引擎，集成状态同步和 脚本线程调度 |
| M4 | 跨组件契约、模型、条件与扩展样式。可另行细分 |
| 原生 | 优先保留 Slint 或宿主入口，不承诺首版语法糖 |
| 实验 | 不进入稳定生成路径，不自动打开实验开关 |

## 从一个例子开始

默认使用 Slint 的 Window、Text 与 Button。只有 Button 需要从标准库导入。以下示例展示等价的生成结果。

```vue
<template>
  <Window title="示例">
    <div class="panel">
      <Text>录制空间</Text>
      <Button>确定</Button>
    </div>
  </Window>
</template>
<style scoped>
.panel { display: flex; flex-direction: column; gap: 8px; padding: 16px; }
</style>
```

```slint
import { Button } from "std-widgets.slint";
export component App inherits Window {
    title: "示例";
    VerticalLayout {
        spacing: 8px;
        padding: 16px;
        Text { text: "录制空间"; }
        Button { text: "确定"; }
    }
}
```

**实现顺序**　先输出原生源码并保留源位置，再用同一 edition 调用 Slint 编译器。M1 对未实现的指令、选择器、单位和组件接口报错。只有已启用脚本模式且语义可保留时，才允许把动态逻辑交给脚本执行。布局能力缺失不能通过引入 JS 引擎解决。

## 1. 文件、组件与作用域

| ID | 阶段 | Slint 能力与参考 | Ruvue 候选写法 | 约束与验收要点 |
| --- | --- | --- | --- | --- |
| S001 | M1 | [UTF-8 源文件](https://docs.slint.dev/latest/docs/slint/reference/language/source-files/) | .ruvue 外层分块 | 唯一 template，可选 script、style。保留字节区间，诊断指回原文。`ruvue-parser` 负责分块 |
| S002 | M1 | [标识符与词法](https://docs.slint.dev/latest/docs/slint/reference/language/lexical-structure/) | 模板保留组件名大小写 | Slint 连字符与下划线等价。规范化后检查冲突，不能合并 item-count 和 item_count [A09](slint-probes.zh-CN.md#a09) |
| S003 | M1 | [component、inherits](https://docs.slint.dev/latest/docs/slint/reference/language/file-structure/) | 一个模板根映射一个组件 | 窗口根与可复用组件分开。禁止自动插入会改变布局的包装层 |
| S004 | M1 | [元素 ID、self、parent、root](https://docs.slint.dev/latest/docs/slint/reference/language/name-resolution/) | 编译器生成局部 ID | 区分脚本声明、循环局部、组件属性与元素引用。嵌套作用域同名须准确解析 |
| S005 | M1 | [import 与别名](https://docs.slint.dev/latest/docs/slint/reference/language/imports/) | 组件适配表按需引入 | 在源文件目录解析相对路径，移动输出目录不改变引用。检测重名和缺失导出 |
| S006 | M4 | [export、重导出](https://docs.slint.dev/latest/docs/slint/reference/language/exports/) | 显式组件公共接口 | 区分文件导出与实例属性权限。循环导入须报告依赖路径 |
| S007 | M4 | [@children](https://docs.slint.dev/latest/docs/slint/reference/language/container-components/) | 默认 slot | 只承诺一个默认插入点。检查子元素所在布局、名称解析和作用域 [A11](slint-probes.zh-CN.md#a11) |
| S008 | 实验 | [命名插槽与转发](https://docs.slint.dev/latest/docs/slint/reference/language/container-components/) | 暂不开放具名 slot | 需 named-slots。普通 @children 不能表达具名分发 [A12](slint-probes.zh-CN.md#a12) |
| S009 | 实验 | [interface、implement](https://docs.slint.dev/latest/docs/slint/reference/language/file-structure/) | 暂不生成接口语法 | 需 interfaces。常规控件映射采用明确的组件清单 |
| S010 | M1 | [弃用标记](https://docs.slint.dev/latest/docs/slint/reference/language/deprecation/) | 转发警告 | 保留诊断级别和源位置，避免生成已弃用的属性或调用 |
| S011 | M4 | [原生 Slint 入口](https://docs.slint.dev/latest/docs/slint/reference/language/imports/) | template lang="slint" 或导入 .slint | 仍检查导出接口。原生块内按 Slint 解释，不隐式套用 CSS |

## 2. 属性、绑定与生命周期

| ID | 阶段 | Slint 能力与参考 | Ruvue 候选写法 | 约束与验收要点 |
| --- | --- | --- | --- | --- |
| S012 | M2 | [in property](https://docs.slint.dev/latest/docs/slint/reference/language/properties/) | input() | 组件内部只读，外部可设置。写入和反向绑定均拒绝 [A02](slint-probes.zh-CN.md#a02) [A22](slint-probes.zh-CN.md#a22) |
| S013 | M2 | [out property](https://docs.slint.dev/latest/docs/slint/reference/language/properties/) | output() | 内部生产、外部只读。不能把输出当作父组件的写入目标 [A01](slint-probes.zh-CN.md#a01) |
| S014 | M2 | [in-out property](https://docs.slint.dev/latest/docs/slint/reference/language/properties/) | model() | 两端可写。单向传值与双向链接分开生成 [A03](slint-probes.zh-CN.md#a03) |
| S015 | M2 | [private property](https://docs.slint.dev/latest/docs/slint/reference/language/properties/) | ref() | 仅本组件访问。暴露给脚本并不自动成为父组件 API |
| S016 | M2 | [单向表达式绑定](https://docs.slint.dev/latest/docs/slint/reference/language/bindings/) | computed()、:prop、插值 | 按需求值并追踪依赖。计算结果在脚本侧只读，检测循环 [A01](slint-probes.zh-CN.md#a01) [A06](slint-probes.zh-CN.md#a06) |
| S017 | M2 | [命令式赋值](https://docs.slint.dev/latest/docs/slint/reference/language/bindings/) | 在事件函数内写 .value | 直接赋值可替换普通绑定。禁止生成每帧回填计算属性的代码 [A05](slint-probes.zh-CN.md#a05) |
| S018 | M2 | [双向链接 `<=>`](https://docs.slint.dev/latest/docs/slint/reference/language/two-way-bindings/) | v-model | 检查两端可写、可链接且同型。禁止在链接中插入数值转换 [A03](slint-probes.zh-CN.md#a03) [A04](slint-probes.zh-CN.md#a04) [A21](slint-probes.zh-CN.md#a21) [A22](slint-probes.zh-CN.md#a22) |
| S019 | M4 | [结构体字段链接](https://docs.slint.dev/latest/docs/slint/reference/language/two-way-bindings/) | v-model 指向可写字段 | 必须验证具体字段及所属对象可写。表达式返回的临时值不作左值 |
| S020 | M3 | [changed 回调](https://docs.slint.dev/latest/docs/slint/reference/language/callbacks/) | 属性变化通知，watch 待定 | 按 Slint 调度处理，不能推导为每次写入都同步触发。测试连续赋值、同值写回 [A23](slint-probes.zh-CN.md#a23) |
| S021 | M2 | [init](https://docs.slint.dev/latest/docs/slint/reference/language/callbacks/) | 初始状态与初始化回调 | 区分创建、首次显示和挂载。不得直接承诺 Vue mounted 时机 [A23](slint-probes.zh-CN.md#a23) |
| S022 | M4 | [global、导出全局对象](https://docs.slint.dev/latest/docs/slint/reference/language/globals/) | 主题或共享服务适配 | 按组件实例上下文管理。验证两个独立窗口的全局状态，不默认进程单例 |

## 3. 类型与跨语言边界

| ID | 阶段 | Slint 能力与参考 | Ruvue 候选写法 | 约束与验收要点 |
| --- | --- | --- | --- | --- |
| S023 | M2 | [静态属性类型](https://docs.slint.dev/latest/docs/slint/reference/property-types/) | TS 泛型或受限推断 | 记录空值、默认值和赋值方向。类型不明时请求显式声明或保留脚本 |
| S024 | M2 | [int、float](https://docs.slint.dev/latest/docs/slint/reference/property-types/numeric-types/) | [有界整数与单精度浮点](../reactivity.zh-CN.md#类型与依赖) | JS number 精度更高。检查舍入、负值、边界、非有限值，不凭初值为整数推断所有后续计算 |
| S025 | M2 | [bool](https://docs.slint.dev/latest/docs/slint/reference/property-types/numeric-types/) | boolean | 条件要求布尔值。JS 隐式真值转换须显式处理 |
| S026 | M1 | [length、physical-length、rem](https://docs.slint.dev/latest/docs/slint/reference/property-types/numeric-types/) | px、phx、rem | 区分逻辑像素和物理像素。测试缩放与字体变化。非零裸数不能直接赋给长度 [A16](slint-probes.zh-CN.md#a16) [A17](slint-probes.zh-CN.md#a17) |
| S027 | M1 | [percent](https://docs.slint.dev/latest/docs/slint/reference/property-types/numeric-types/) | 限定位置的百分比 | 分别定义宽、高的参考对象。拒绝没有参考值的百分比 [A16](slint-probes.zh-CN.md#a16) |
| S028 | M4 | [duration、angle](https://docs.slint.dev/latest/docs/slint/reference/property-types/numeric-types/) | ms、s、deg 等白名单 | 先校验量纲与目标类型，再做单位转换。禁止将时间当作长度 |
| S029 | M1 | [string 与插值](https://docs.slint.dev/latest/docs/slint/reference/property-types/strings/) | 静态文本、M2 起支持动态拼接 | 保留 Unicode 与转义，防止文本被拼成 Slint 代码。trim 等缺失方法交脚本 [A20](slint-probes.zh-CN.md#a20) |
| S030 | M1 | [color、brush](https://docs.slint.dev/latest/docs/slint/reference/property-types/colors-and-brushes/) | 颜色常量、主题变量 | 检查目标需要纯色还是画刷。测试透明度与通道顺序，不把渐变强转为纯色 |
| S031 | M4 | [渐变与颜色运算](https://docs.slint.dev/latest/docs/slint/reference/property-types/colors-and-brushes/) | 受限渐变、原生颜色函数 | 验证方向、色标、透明度与主题切换，禁用不等价的 CSS 函数 |
| S032 | M1 | [image、@image-url](https://docs.slint.dev/latest/docs/slint/reference/property-types/images/) | 静态图片来源 | 按原始文件解析资源，验证路径与缺失资源。动态解码交宿主 |
| S033 | M4 | [struct、enum](https://docs.slint.dev/latest/docs/slint/reference/language/structs-and-enums/) | 声明式记录与枚举 | 校验字段名、缺省值与枚举成员，避免把任意 JS 对象降为结构体 |
| S034 | M4 | [内建结构体](https://docs.slint.dev/latest/docs/slint/reference/property-types/builtin-structs/) | 类型化事件参数 | 逐字段映射坐标、修饰键等，校验单位与只读性 |
| S035 | M1 | [内建枚举](https://docs.slint.dev/latest/docs/slint/reference/property-types/builtin-enums/) | 组件属性和样式枚举 | 按目标类型解析同名枚举，未知值报错 |
| S036 | M4 | [数组与 Model](https://docs.slint.dev/latest/docs/slint/reference/property-types/arrays-and-models/) | v-for 的数据源 | 区分静态数组、行级更新与模型替换。测试增删、排序和空模型 |
| S037 | 原生 | [easing、键值、特殊数据类型](https://docs.slint.dev/latest/docs/slint/reference/property-types/other-types/) | 原生适配表 | 按目标 API 处理非普通标量，限制生命周期，不默认序列化 |
| S038 | M2 | [显式和隐式转换](https://docs.slint.dev/latest/docs/slint/reference/language/type-conversions/) | 类型检查后生成转换 | 数值转字符串须验证格式一致，金额、固定小数、国际化优先保留脚本 |

## 4. 表达式、函数与事件

| ID | 阶段 | Slint 能力与参考 | Ruvue 候选写法 | 约束与验收要点 |
| --- | --- | --- | --- | --- |
| S039 | M2 | [字段、索引、条件表达式](https://docs.slint.dev/latest/docs/slint/reference/language/expressions/) | 插值与绑定内的纯表达式 | 模板顶层取值自动解包。脚本保留 .value。验证越界和分支类型 |
| S040 | M2 | [算术、比较、逻辑运算](https://docs.slint.dev/latest/docs/slint/reference/language/operators/) | 同语义运算符白名单 | JS +、相等性及短路返回值需单独分析，必要时加括号或退回脚本 |
| S041 | M2 | [语句块、局部变量、条件及赋值](https://docs.slint.dev/latest/docs/slint/reference/language/statements/) | 具名事件函数 | 独立的 count.value++ 可在类型安全时改为 += 1。值被使用时保留自增前的结果 [A29](slint-probes.zh-CN.md#a29) |
| S042 | M2 | [函数与可见性](https://docs.slint.dev/latest/docs/slint/reference/language/functions/) | 本地具名函数 | 默认私有，显式公开需声明。检查参数个数、返回类型和调用位置 |
| S043 | M2 | [pure、惰性求值](https://docs.slint.dev/latest/docs/slint/reference/language/evaluation-and-purity/) | computed 的原生转换门槛 | 禁止把有副作用的调用放入绑定。外部函数只有具备可信纯度声明时才可进入 [A07](slint-probes.zh-CN.md#a07) [A08](slint-probes.zh-CN.md#a08) |
| S044 | M2 | [callback、连接与参数](https://docs.slint.dev/latest/docs/slint/reference/language/callbacks/) | @click="increment" 等 | 由组件适配层查找真实回调，检查签名与参数顺序 [A27](slint-probes.zh-CN.md#a27) |
| S045 | M4 | [带返回值的回调](https://docs.slint.dev/latest/docs/slint/reference/language/callbacks/) | 显式类型事件提案 | 原生同步返回必须当场给值，不能用 Promise 替代 |
| S046 | M4 | [回调别名](https://docs.slint.dev/latest/docs/slint/reference/language/two-way-bindings/) | event() 转发提案 | 回调转发与属性双向链接分开建模，验证签名兼容 |
| S047 | M2 | [Math](https://docs.slint.dev/latest/docs/slint/reference/global-functions/math/) | 受限数学函数 | 逐函数验证精度、舍入和异常输入。Math.max 语法通过不等于 JS 语义完全相同 [A30](slint-probes.zh-CN.md#a30) |
| S048 | 原生 | [Platform](https://docs.slint.dev/latest/docs/slint/reference/platform/) | 平台能力适配 | 区分平台查询和平台服务，按实际目标验证 |
| S049 | M1 | [FontWeight](https://docs.slint.dev/latest/docs/slint/reference/global-namespaces/font-weight/) | 字重常量 | 分别处理原生字体字重与组件库的字重枚举 |
| S050 | M4 | [@tr、资源及全局函数](https://docs.slint.dev/latest/docs/slint/reference/global-functions/builtinfunctions/) | 翻译与诊断扩展 | 静态提取翻译键并保留上下文、复数和替换参数。debug 仅用于允许副作用的位置 [A26](slint-probes.zh-CN.md#a26) |
| S051 | M3 | [原生表达能力之外的逻辑](https://docs.slint.dev/latest/docs/slint/reference/language/evaluation-and-purity/) | JS 引擎执行 | 异步、动态对象、引用逃逸等交给脚本。原生限定模式报错。通用原生绑定由引擎侧评估 |

## 5. 条件、重复、状态和动画

| ID | 阶段 | Slint 能力与参考 | Ruvue 候选写法 | 约束与验收要点 |
| --- | --- | --- | --- | --- |
| S052 | M4 | [if 条件元素](https://docs.slint.dev/latest/docs/slint/reference/language/repetition-and-conditional-elements/) | v-if | 控制实例存在性。与 visible 保留实例区分，验证切换后的局部状态与焦点 [A10](slint-probes.zh-CN.md#a10) [A25](slint-probes.zh-CN.md#a25) |
| S053 | M4 | [for、行数据与索引](https://docs.slint.dev/latest/docs/slint/reference/language/repetition-and-conditional-elements/) | v-for | 索引和行变量仅在子树内有效。不能假设 Vue key 复用规则 [A10](slint-probes.zh-CN.md#a10) [A24](slint-probes.zh-CN.md#a24) |
| S054 | 实验 | [match 元素](https://docs.slint.dev/latest/docs/slint/reference/language/repetition-and-conditional-elements/) | 暂保留条件分支 | 需 match，不能把实验特性作为默认代码生成依赖 |
| S055 | M4 | [states 与 when](https://docs.slint.dev/latest/docs/slint/reference/language/states-and-transitions/) | :state(name) 提案 | 按原生顺序确定有效状态，验证多个条件同时成立、无匹配时恢复基础绑定 [A18](slint-probes.zh-CN.md#a18) |
| S056 | M4 | [状态覆盖](https://docs.slint.dev/latest/docs/slint/reference/language/states-and-transitions/) | 条件属性和动态类的受限组合 | 禁止改写已双向绑定的属性。区分条件变化与命令式赋值 |
| S057 | M4 | [animate](https://docs.slint.dev/latest/docs/slint/reference/language/animations/) | transition 的属性子集 | 仅开放可动画类型，逐项验证 duration、easing、延迟和中断 [A18](slint-probes.zh-CN.md#a18) |
| S058 | M4 | [transitions 的 in / out](https://docs.slint.dev/latest/docs/slint/reference/language/states-and-transitions/) | 进入与退出状态扩展 | 明确方向和优先级，不能用单一常驻动画覆盖所有过渡 |

## 6. 几何与 CSS Lite 布局

M1 已实现的布局子集和标准 Palette 绑定见 [CSS Lite](../css-lite.zh-CN.md)。下表中的验收项包含后续验证目标。

| ID | 阶段 | Slint 能力与参考 | Ruvue 候选写法 | 约束与验收要点 |
| --- | --- | --- | --- | --- |
| S059 | M1 | [x、y、width、height、z](https://docs.slint.dev/latest/docs/slint/reference/language/geometry/) | 几何属性、层次扩展 | 区分自由定位与布局管理。不要把 z 当作完整 CSS 堆叠上下文 |
| S060 | M1 | [min、max、preferred 尺寸](https://docs.slint.dev/latest/docs/slint/reference/layouts/overview/) | 最小、最大与首选尺寸 | 检查显式尺寸和约束冲突，禁用浏览器内容盒假设 |
| S061 | M1 | [HorizontalLayout](https://docs.slint.dev/latest/docs/slint/reference/layouts/horizontallayout/) | display:flex，方向 row | 单行，默认不换行。明确主轴对齐与子项伸缩 [A14](slint-probes.zh-CN.md#a14) |
| S062 | M1 | [VerticalLayout](https://docs.slint.dev/latest/docs/slint/reference/layouts/verticallayout/) | flex-direction:column | 单列，检查高度限制和嵌套布局。条件或重复元素按 edition 1.19 验收 [A24](slint-probes.zh-CN.md#a24) |
| S063 | M1 | [spacing、padding](https://docs.slint.dev/latest/docs/slint/reference/layouts/overview/) | gap、padding 及单边值 | 布局容器处理内边距。Rectangle 接受 padding 声明不能证明会自动排布子项 [A28](slint-probes.zh-CN.md#a28) |
| S064 | M1 | [horizontal-stretch、vertical-stretch](https://docs.slint.dev/latest/docs/slint/reference/layouts/overview/) | 同名扩展 | 按轴分配可用空间，验证子项上限，不能机械替换 CSS flex-grow |
| S065 | M1 | [FlexboxLayout](https://docs.slint.dev/latest/docs/slint/reference/layouts/flexboxlayout/) | 显式 flex-wrap:wrap | 原生默认 wrap，CSS 默认 nowrap。生成时明确换行策略，测窄窗口和反向排列 [A13](slint-probes.zh-CN.md#a13) |
| S066 | M1 | [alignment、cross-axis-alignment](https://docs.slint.dev/latest/docs/slint/reference/layouts/flexboxlayout/) | justify-content、align-items 子集 | 按枚举白名单映射，验证主轴、交叉轴及额外空间分配 |
| S067 | M1 | [cross-axis-line-alignment、spacing-horizontal/vertical](https://docs.slint.dev/latest/docs/slint/reference/layouts/flexboxlayout/) | align-content、column-gap、row-gap | 仅在对应布局开放，区分行间与列间距 |
| S068 | M1 | [layout-order、cross-axis-self-alignment](https://docs.slint.dev/latest/docs/slint/reference/layouts/flexboxlayout/) | order、align-self 子集 | 验证重排后的视觉顺序、焦点顺序和辅助技术读序 [A13](slint-probes.zh-CN.md#a13) |
| S069 | M1 | [GridLayout、Row](https://docs.slint.dev/latest/docs/slint/reference/layouts/gridlayout/) | 有限 grid 与显式行列 | row、col 从 0 开始，区分位置与跨度。拒绝未定义的 CSS 自动放置及轨道算法 [A15](slint-probes.zh-CN.md#a15) |
| S070 | M1 | [默认尺寸与定位](https://docs.slint.dev/latest/docs/slint/reference/language/geometry/) | 未声明时保留原生默认值 | 避免生成 0px 占位值。检查父子尺寸依赖形成的绑定环 |

## 7. 绘制、文本与资源

| ID | 阶段 | Slint 能力与参考 | Ruvue 候选写法 | 约束与验收要点 |
| --- | --- | --- | --- | --- |
| S071 | M1 | [visible、opacity、clip](https://docs.slint.dev/latest/docs/slint/reference/common/) | :visible、透明度与裁剪 | 三者行为独立。不可见不等于销毁，需测布局、输入与焦点 [A25](slint-probes.zh-CN.md#a25) |
| S072 | M4 | [变换、坐标换算](https://docs.slint.dev/latest/docs/slint/reference/common/) | 受限 transform 或原生属性 | 逐后端确认旋转中心、绘制和命中区域，避免把绘制变换当作布局尺寸 |
| S073 | M1 | [Rectangle 边框、背景、圆角](https://docs.slint.dev/latest/docs/slint/reference/elements/rectangle/) | div 与背景、边框属性 | 有装饰的布局可能需要外层 Rectangle。验证包装前后尺寸、裁剪与引用关系 |
| S074 | M4 | [阴影等视觉效果](https://docs.slint.dev/latest/docs/slint/reference/elements/rectangle/) | 显式效果属性白名单 | 验证渲染器能力与成本，拒绝未支持的 backdrop-filter [A19](slint-probes.zh-CN.md#a19) |
| S075 | M1 | [Text](https://docs.slint.dev/latest/docs/slint/reference/elements/text/) | 原生 Text 或可选 Text | 映射字阶、换行、截断、对齐和颜色。组件属性与底层属性分别校验 |
| S076 | 原生 | [StyledText](https://docs.slint.dev/latest/docs/slint/reference/elements/styledtext/) | 显式富文本组件 | 使用原生支持的标记子集。不得承诺 HTML 或 v-html |
| S077 | M1 | [Image](https://docs.slint.dev/latest/docs/slint/reference/elements/image/) | 图片组件适配 | 测试缩放、裁切、源矩形、宽高比与高 DPI 资源 |
| S078 | 原生 | [Path](https://docs.slint.dev/latest/docs/slint/reference/elements/path/) | 原生路径组件 | 保留路径命令、填充和描边。不能把任意 SVG 文档当作路径 |
| S079 | M1 | [accessibility 属性](https://docs.slint.dev/latest/docs/slint/reference/common/) | 组件标签与可访问描述 | 优先组件原生语义，核对角色、名称、状态与动作，避免重复朗读 [A26](slint-probes.zh-CN.md#a26) |

## 8. 输入、手势与拖放

| ID | 阶段 | Slint 能力与参考 | Ruvue 候选写法 | 约束与验收要点 |
| --- | --- | --- | --- | --- |
| S080 | M2 | [TouchArea](https://docs.slint.dev/latest/docs/slint/reference/gestures/toucharea/) | 控件回调或明确的指针区域 | 优先组件 activate，不能用 Mouse 点击替代键盘激活。验证按下、移出、取消 |
| S081 | M4 | [Flickable](https://docs.slint.dev/latest/docs/slint/reference/gestures/flickable/) | 滚动容器适配 | 区分视口和内容坐标，测试嵌套滚动、边缘和滚轮 |
| S082 | 原生 | [SwipeGestureHandler](https://docs.slint.dev/latest/docs/slint/reference/gestures/swipegesturehandler/) | 滑动手势扩展 | 验证方向、取消与滚动竞争 |
| S083 | 原生 | [ScaleRotateGestureHandler](https://docs.slint.dev/latest/docs/slint/reference/gestures/scalerotategesturehandler/) | 缩放与旋转手势扩展 | 按设备验证多点、中心坐标和取消 |
| S084 | 原生 | [DragArea](https://docs.slint.dev/latest/docs/slint/reference/drag-and-drop/dragarea/) | 拖动源 | 限制数据格式和生命周期，取消时清理资源 |
| S085 | 原生 | [DropArea](https://docs.slint.dev/latest/docs/slint/reference/drag-and-drop/droparea/) | 放置目标 | 显式处理允许的操作、MIME 类型和拒绝路径 |
| S086 | M4 | [按键与焦点导航](https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/overview/) | 键盘事件适配 | 验证 Tab 顺序、快捷键、修饰键和输入法组合状态 |
| S087 | M4 | [FocusScope、焦点转发](https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/focusscope/) | 组件焦点接口 | 验证接收或忽略返回值，禁止将同步处理改成异步返回 |
| S088 | M2 | [TextInput](https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/textinput/) | TextInput 与 v-model | 区分文本编辑、提交和程序赋值。避免触发回写循环 [A21](slint-probes.zh-CN.md#a21) [A22](slint-probes.zh-CN.md#a22) |
| S089 | 原生 | [TextInputInterface](https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/textinputinterface/) | 虚拟键盘适配 | 按后端验证输入焦点、候选与组合文本 |

## 9. 窗口、宿主与组件库

| ID | 阶段 | Slint 能力与参考 | Ruvue 候选写法 | 约束与验收要点 |
| --- | --- | --- | --- | --- |
| S090 | M1 | [Window](https://docs.slint.dev/latest/docs/slint/reference/window/window/) | Window | 静态标题、尺寸与根布局。宿主负责创建和事件循环 |
| S091 | M4 | [Dialog](https://docs.slint.dev/latest/docs/slint/reference/window/dialog/) | 对话框适配 | 保留平台按钮角色及排序，区分内容布局和宿主模态行为 |
| S092 | M4 | [PopupWindow](https://docs.slint.dev/latest/docs/slint/reference/window/popupwindow/) | 弹出层接口 | 检查锚点坐标、关闭策略、焦点归还及重复开关 |
| S093 | M4 | [ContextMenuArea 与菜单](https://docs.slint.dev/latest/docs/slint/reference/window/contextmenuarea/) | 优先标准菜单组件 | 保留键盘路径、禁用状态与子菜单。系统菜单依赖后端 |
| S094 | 原生 | [Tooltip](https://docs.slint.dev/latest/docs/slint/reference/window/tooltip/) | 组件提示接口 | 验证触发、延时和无障碍描述，避免重复提示 |
| S095 | 原生 | [WindowMoveArea](https://docs.slint.dev/latest/docs/slint/reference/window/windowmovearea/) | 无边框窗口拖动区域 | 排除可交互控件，按平台验证窗口移动 |
| S096 | 原生 | [SystemTrayIcon](https://docs.slint.dev/latest/docs/slint/reference/window/systemtrayicon/) | 独立顶层组件与宿主适配 | 不能作为 Window 子元素。核实平台支持、可见性及退出条件 |
| S097 | M3 | [Timer](https://docs.slint.dev/latest/docs/slint/reference/timer/) | 组件作用域计时器提案 | 验证启动、停止、重复和销毁。区别脚本计时器与原生事件循环 |
| S098 | M1 | [标准控件与样式](https://docs.slint.dev/latest/docs/slint/reference/std-widgets/overview/) | 标准控件按需自动导入，扩展库显式启用 | 按真实导出名和属性签名建表。Slint 标准控件与外部组件 分别维护，不能只替换前缀 |
| S099 | M3 | [宿主回调与原生视图](https://docs.slint.dev/latest/docs/slint/reference/common/) | 脚本线程调度和资源引用 | 原生绘制能力按平台验证。Ruvue 负责视图生命周期，通用模块注册与 JS 互操作留给引擎适配层 |

## 首轮验收与升级检查

1. **静态页面**。对上面的示例检查组件导入、布局方向、间距和标签。负例覆盖重名、未知属性、缺失资源、非法单位。生成物不得依赖 JS 引擎。
2. **计数器**。验证引用传递、输入只读、双向绑定、纯计算和回调。单测必须区分“可以通过 Slint 编译”和“与原脚本行为一致”。
3. **Recorder**。以手写 Slint + 同一脚本为对照，比较初始画面、修改时长、编辑名称、主题切换与重置。脚本的字符串修剪与定点格式化必须明确保留执行路径。
4. **跨后端**。缩放、字体、焦点、输入法、辅助功能、手势、托盘与 GPU 合成需要运行测试。未测试平台保持未验证状态。
5. **升级**。记录包版本与 edition，重新执行 A01–A30，检查失败原因、警告及实验开关，再更新对应 S 编号。新条目追加新编号，保留原编号便于追踪。

## 参考基线与证据

每行链接指向滚动更新的官方参考。复核历史行为时优先使用本地 Cargo 包对应的[编译器源码快照](https://github.com/slint-ui/slint/tree/5d235f5fbf237c74d18c1c6af4dd1821fe46acd0/internal/compiler)和本次编译记录。

- [语言规范入口](https://docs.slint.dev/latest/docs/slint/reference/language/)与 [Editions](https://docs.slint.dev/latest/docs/slint/guide/language/concepts/editions/)说明版本选择。1.19 对条件和重复元素尺寸、状态未命中时的几何值、绑定环诊断有变化。
- [Slint 1.19.1 构建库](https://docs.rs/slint-build/1.19.1/slint_build/)用于样例验证。检查本地包的 .cargo_vcs_info.json 得到上面的源码提交。
- [内建元素](https://github.com/slint-ui/slint/blob/5d235f5fbf237c74d18c1c6af4dd1821fe46acd0/internal/compiler/builtin_elements.rs)、[类型注册](https://github.com/slint-ui/slint/blob/5d235f5fbf237c74d18c1c6af4dd1821fe46acd0/internal/compiler/typeregister.rs)与[实验开关](https://github.com/slint-ui/slint/blob/5d235f5fbf237c74d18c1c6af4dd1821fe46acd0/internal/compiler/experimental_features.rs)用于区分已注册能力和默认开放范围。闭包、组件工厂、命名插槽等不得仅凭解析器能识别就声明可用。
