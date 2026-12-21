# CSS 封版记录

当前状态为集成验证中，尚未封版。冻结范围见 [CSS 契约](css-contract.zh-CN.md)，已知局限参见[问题台账](css-compat-issues.zh-CN.md)。

## 集成基线

- `8325a1c` 的父提交为 Web API 主线 `02c7a93` 和 CSS 分支 `94c97af`。HTML 和属性分支 `5103326` 已包含在 CSS 分支内。
- 保留主线统一的渲染器生成入口、标准事件观察器和浮点断点。RVUI Bindings 的位 4 表示 Popover，Paint 的 scroll_flags 位 2 表示指针命中排除。仅保留当前动画轨道。
- 注册表依赖的静态探针与完整桌面行为分别取证。注册表 Ruvis 0.2.3 缺少标准事件输入，在 Theme-live 遇到点击事件诊断。完整桌面联验使用冻结的 Ruvis `141f46d`，无需改动 Ruvis。

## 验收

在仓库根目录执行 `python tools/css-seal.py --core` 验证核心契约。桌面环境需安装 Pillow、Playwright、Node.js 和 npm，设置 RUVIS_PATH 指向具备所需能力的 Ruvis 后，执行 `python tools/css-seal.py --browser <Chrome可执行文件>`。两种模式分别输出报告。失败后不得沿用旧报告。

原始样式来源和哈希见 [samples.json](../tools/css-compat/samples.json)。注册表诊断基线取自 `94c97af` 的 101 个用例，按文件、字节位置、类型、消息和次数比较。视觉基线核对 69 个用例身份及原阈值。Gallery 独立验证六库的初始、焦点及稳定状态。任何差异均需复核，禁止自动刷新基线。

## 放行条件

- S1–S7 的清单、级联与行为验证、跨语言和生命周期、契约与清理全部完成。
- S8 核心与完整验收成功，保留实际执行记录及候选版本。
- S9 实际应用和三项独立复核完成。已知 P0、P1 清零，P2 记录复现、影响及证据。P3 需求单独排期。
- 协调主线集成后对同一版本再次完整验证。
