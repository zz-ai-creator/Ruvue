# M23.1 原生组件接口阶段复审

本轮以原生 Rust 组件验证输入、模型、事件及插槽。运行方式见[原生视图](native-views.zh-CN.md)。P0、P1 总体验收继续按[架构方案](rust-first.zh-CN.md)执行。

## 已验证

- `cargo test --locked -p ruvue-cli --test rust_views native_task_scenarios -- --ignored --test-threads=1` 实跑 11 个场景，浅深色各 1× 和 2×，共 44 组、1156 步。每组断言行为为 Rust、引擎 native、requiresVm=false、诊断为空。
- `controlled`、`local-model`、`optional` 分别为 59、9、14 步。另用 `RUVUE_NATIVE_FULL=0` 和 `1` 对三例逐一交叉检查两主题两倍率，24 组都通过。覆盖父级拒绝两次、直接绑定先赋值后通知、无关属性变化保留本地值、外部种子变化和缺省值。
- `public-names` 检查两种名称拼写、事件和投影按钮的父级作用域。`float-ports` 检查两种宽度的浮点及模型写回。`cargo test --locked -p ruvue-compiler --test rust_contract` 检查存在性、名称碰撞和接口宽度。
- 以 `float-ports` 为基础，在独立副本中分别用 `f64::NAN` 初始化 price、用 `f32::INFINITY` 发送 Measured。第一例在初始求值时报错，第二例点击 Raise 时拒绝整批事件。视图层单测另覆盖除零和溢出。
- 工作区常规测试本轮运行 167 项通过、38 项默认忽略。追加浮点绑定负例后单独复跑 `rust_views` 12 项通过、7 项默认忽略。`cargo fmt --all --check` 与工作区全目标严格 Clippy 通过。

## 边界

`rustAbi` 版本 1 记录 Rust 端口类型。跨语言编解码和 TS/JS 组件共用实例尚待 M24 实测。浮点要求同宽，模板的非整数小数字面量是 f64。数组与记录跨组件端口、生命周期与引用、跨包公开注册及真实嵌套 Dialog 尚未在此阶段验收。当前测试使用原生宿主，未恢复 Rufluent 联调。
