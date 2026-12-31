# 已审定的桌面事件差异

[固定清单](desktop-943.json) 只适用于交接台账中的 41 路。每条保留记录包含原始脚本的 SHA-256、组别、用例名、审定理由和完整比较行的摘要。路数和比较项分别统计。一条比较行可能包含多次事件。

| 保留理由 | 路数 | 严格差异项 | 适用范围 |
|---|---:|---:|---|
| 组合事件的可取消性 | 28 | 28 | [UI Events 的 compositionupdate](https://w3c.github.io/uievents/#event-type-compositionupdate) 与 [compositionend](https://w3c.github.io/uievents/#event-type-compositionend) 都不可取消。保留 false。|
| 桌面 Escape 与浏览器注入 | 8 | 16 | 未被阻止的桌面 Escape 取消预编辑。浏览器参考向 CDP 注入组合与按键，随后显式提交。改用成对的 keyEdge 后，四档值及历史一致，事件只余可取消性。此结论不推及真实系统候选窗口。|
| 禁用后的 SVG 释放 | 5 | 6 | 松手即停。浏览器参考的四档长按分别多 4 次请求，600 ms 路径多 6 次，同一片段被两个检查点读取。共 22 次，不能让松开后的计时器继续改值。|

## 回归规则

在仓库根目录运行以下命令，RESULTS 指向同一轮完整的原始比较结果和依赖回执。

    python -B tools/events/regression_delta.py tools/events/retained/desktop-943.json RESULTS

程序按组别、用例和脚本哈希匹配，再逐个消耗完整比较行的摘要。重复次数增多、输入变更后仍有差异、实际值或预期值变化都会报告。已消失的差异不报警。原始记录仍保留全部严格比较结果。

结果目录应包含 counts.json、各组的 GROUP-report.json 和 proof.json。证明文件必须标明原台账摘要、当前 `tools/ci-baseline.json` 的 `renderer` 快照摘要（`sha256:…`）和各宿主的实际依赖来源。历史清单中的 renderer 和 cli 仅用于追溯。缺少用例、报告不完整、依赖混用均须单独处理。不得用报告缺失表示问题消失，也不得从新输出自动更新清单。

此清单不覆盖视觉差异、其他交互路径、操作系统输入法或未验证的事件。原始场景、来源与完整性验收继续执行。
