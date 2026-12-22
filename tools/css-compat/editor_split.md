# Ruvis 输入特性拆分联验

Windows x64 软件宿主，Ruvue `58ae430`，通过 git archive 固定 Ruvis `f338f5b` 和 `fcc31ec`。
测试副本仅将本地路径的版本校验改为 0.2.6。运行窗口化场景时另在测试副本显式启用 large-editor 并调用 set_editor_window。
未更改正式 CLI、默认特性或注册表锁。

## 桌面 Release

先生成 `--host-features window` 的静态宿主。执行
`python tools/css-compat/editor_split.py HOST RUVIS OUT TARGET window text-input`
时，HOST 包含生成的 main.rs、Cargo.toml 和 Cargo.lock，第二个参数指向 Ruvis 归档目录。
每组使用新 OUT 和独立 Ruvis 源目录，共享第三方依赖缓存。脚本只替换清单中的 Ruvis 依赖行。
用 result.json 核对源码摘要、实际特性、包体、编译单元和耗时，保留失败的 errors.log。

| 同一普通 textarea 宿主，源码摘要 3eee176193 | 字节 | 编译秒 |
|---|---:|---:|
| f338f5b window | 9,971,200 | 95.47 |
| fcc31ec window,text-input | 9,958,912 | 59.56 |
| fcc31ec window,large-editor，未调用窗口化 | 9,972,224 | 锁等待，排除 |

编译时间为单次 cargo rustc --locked --release，重建 ruvis-dwrite、ruvis-surface-win、ruvis 和生成应用。
机器存在并行负载，无法归因编译速度变化。启用窗口化调用的另一份源码摘要为 0e49f9d190，
基线与候选分别为 9,972,224 和 9,973,760 字节。初次复用了窗口化生成器的缓存，按生成源码重新分类并单独重建普通组。

纯 window 下普通 Label 和 textarea 均因生成宿主静态引用 ui::Editor 等接口编译失败。
补加 text-input 后两份均通过，Label 为 9,972,736 字节。text-input 不提供 set_editor_window。
现有 Ruvue CLI 白名单未接受两个新名称。本次直接核对生成清单，后续通用精简宿主需要 text-input，
若要仅依赖 window，必须先裁掉无输入应用中的编辑器引用。

## 离屏行为

默认 ui 用 editor_long.py 的 1,000 行 27 步和 text_editor.py --exercise --modern 的 11 步。
两版 rust-view 与 static-rust 均通过，跨版本 10 张完整截图 RGB 相同。
候选 ui,large-editor 显式窗口化 1,000 和 10,000 行两宿主均通过。
不涉及原生系统 IME、GPU、注册表发布或主线切换。
