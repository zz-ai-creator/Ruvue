# E0 标准事件架构与性能复审

复审基线为 [E0～E4 方案](events-standard.zh-CN.md) 的 b2a7fac，Ruvis 使用 0.2.3。结论是独立 Rust 契约可进入后续接入评审。本轮停在 E0。应用仍走已有宿主路径，尚不能声明原生事件符合该标准。

## 分层和验收

| 阶段 | 责任与证据 | 边界 |
|---|---|---|
| E0.0 | ruvue-view 的 events.rs 集中声明 68 个名称、接口、目标、传播和取消条件。CLI 每项提供 E0.registry 对应编号 | 33 项有可构造的内核载荷，35 项仅登记。fields 描述目标接口，不能据此判断字段已经可读 |
| E0.1 | ruvue-runtime 的 events.rs 将可复制数据与借用的 Context 分开。编译失败用例约束权限生命周期，元素身份跨卸载失效 | 合成事件不授予可信输入权限。UI 线程持有逻辑树，不向工作线程暴露 Scene |
| E0.2 | standard_events.rs 验证固定路径、分阶段快照、移除、重入、取消与回滚。activate 在目标仍存活且未取消时提交 | 预激活的撤销由调用方提供。没有为任意外部副作用提供事务，也未接管原生默认动作 |
| E0.3 | compiler 和 view 的 event_binding.rs 分离模板解析与监听计划。方法引用、显式调用、修饰符顺序、动态换绑和组件参数单独检查 | 组件 emit 无原生路径。显式投影只覆盖已解析的表达式子集。CLI 集成测试手工连接载荷投影与 Rust 回调，未生成完整业务调用 |
| E0.4 | apps/cli/tests/events.rs 核对真实模板属性、内核调用及 CLI 与生成文件。双语参考、JSON、TS 由同一契约生成 | eventContract 的 templateReady 和 nativeRouting 均为 false。TS 声明需要 DOM 类型库，QuickJS 和 V8 尚未接入 |

Rust 应用可通过 ruvue::events 使用内核。无默认特性的正常依赖树未引入 VM 或模板编译器。标准路径不接受旧参数别名，不提供兼容开关。现存应用事件路径未在本阶段整体迁移，不能把旧宿主的运行结果记作新接口验收。

## 正确性与取舍

派发前固定目标到根的路径，每个阶段再取监听快照。调用用户代码前释放树借用，允许派发其他事件。同一事件的重入被拒绝。once 在调用前移除，已被移除的监听通过共享标记跳过。停止传播、立即停止和取消默认动作独立判断，passive 不可取消。动态站点换绑失败时解除旧订阅，避免错误事件继续进入旧回调。

与 Ruvis 核对了 354f35c 的原生边界。Scene 派发返回激活目标时可能已改变状态。键盘监听返回值同时影响传播和默认行为，触点首接收者也没有逐指针转交接口。后续接入须验证默认动作执行前的取消、捕获交接、IME 与 Escape 优先级及卸载后激活资格。原生结构更新须避开 Scene 回调的可变借用。现阶段没有以事后通知模拟取消。

## 性能与重放

Windows 本机 Release 微基准使用 9 层路径、8 个冒泡监听器，每批 1,000 次派发，101 批。统计量取各批平均每次派发的耗时，不能当作单事件的尾延迟。

| 版本 | P50 ns | P95 ns |
|---|---:|---:|
| 回调前重新扫描 | 1179 | 1206 |
| 移除标记首测 | 1064 | 1098 |
| 移除标记最终复测 | 1096 | 1171 |

常规派发工作量随路径深度及候选监听总数增长，仍会构造路径、分阶段分配快照并克隆引用。单次显式移除需要扫描节点监听列表，密集 once 场景仍可能退化。卸载需要扫描逻辑树建立子级关系。未测大树卸载、长期内存、VM 跨界、系统输入到呈现耗时，暂不据此引入缓存或对象池。

```powershell
cargo test --locked --workspace
cargo test --locked --release -p ruvue-runtime --test standard_events cost -- --ignored --nocapture
cargo tree --locked -p ruvue --no-default-features -e normal
cargo build --locked -p ruvue-cli
python tools/docs.py target/debug/ruvue.exe --check
tsc --noEmit --strict --lib es2022,dom types/events.d.ts
```

工作区 385 通过、0 失败、50 默认忽略，另单跑上述性能用例。严格 Clippy 和 TypeScript 5.9.3 声明检查通过。计数器 static-rust 与 rust-view 各 7 步通过，均无需 VM。该对照只验证既有两条执行路径。后续需在相同真实输入下对照两条路径的传播顺序与取消结果，不能仅比较截图。
