# 构建缓存与开发宿主

[English](build-cache.md)

## 存储与生命周期

CLI 生成的应用统一进入用户缓存。共享依赖与可淘汰应用分开管理，记录最近访问、引擎、构建模式、标识和计费字节。先按过期时间清理，再按最近最少使用顺序控制容量。构建和运行期间持有共享锁，维护需要独占访问，繁忙时跳过。显式导出、用户工程和注册表源码不参与淘汰。

## 构建复用

跨项目共享 Cargo 依赖。根据生成源码、依赖位置、资源、引擎、渲染器、执行模式和构建配置生成稳定的宿主标识。由 Cargo 检查传递依赖与工具链变化。临时构建关闭增量和调试符号，尽量避免重复存储可执行文件。验收涵盖重复运行、输入变更、跨项目复用、双引擎、淘汰与并发保护。

## 共享开发宿主

兼容的开发宿主可加载新视图，省去重复编译可执行文件。视图携带模板数据、样式、绑定和资源引用。二进制格式和 IR 版本由 [RVUI 编解码器](../crates/ruvue-view/src/binary.rs)定义。格式不匹配时用同版本 CLI 重新生成文档。宿主复用和[保留状态的热更新](guide/reload.zh-CN.md)具有不同的生命周期。

- 默认使用 `RUVUE_DEV_HOST=auto`。共享宿主支持命名网格线、命名跨度和网格区域。原生扩展、不支持的表达式及超过 128 MiB 的文档走专用编译路径。JSON 的 `fallbackReason` 给出原因。
- 使用 `required` 严格检查开发宿主，使用 `off` 对照专用宿主。JSON 输出 `execution`，共享模式还提供 `irBytes`。共享模式的 `executable` 需要配套的内部文档协议。
- 检查和桌面模式、不同引擎及渲染器各自使用独立宿主。复用时 Cargo 仍检查依赖。在兼容配置下，修改模板、CSS 和脚本可跳过 Rust 编译与链接。`build`、`--release`、通过 `RUVUE_OUTPUT_DIR` 显式导出以及直接 Cargo 构建均保留独立编译路径。

## 使用方法

用 `ruvue cache info` 查看配置文件位置。Windows 默认是 `%LOCALAPPDATA%/Ruvue/config.toml`，其他平台使用 `$XDG_CACHE_HOME/Ruvue/config.toml` 或 `~/.cache/Ruvue/config.toml`。可用 `RUVUE_CONFIG` 指定文件。默认根目录为上述平台缓存目录，配置中的相对路径以配置文件为基准，`RUVUE_CACHE_DIR` 优先。

```toml
[cache]
directory = "cache-data"
max-size = "10GB"
max-age = "7d"
auto-prune = true
```

```sh
ruvue cache info --json
ruvue cache list --json
ruvue cache prune --dry-run
ruvue cache prune
ruvue cache clean --dry-run
ruvue cache clean
ruvue cache prune --legacy --dry-run
```

容量支持整数 B、KB、MB、GB、MiB、GiB，时间支持整数秒、分钟、小时、天，后缀分别为 s、m、h、d。默认上限 10 GB，闲置期限 7 天。自动维护在构建宿主之前尝试执行，繁忙时跳过，并保护本次请求的宿主。最新一次构建可能使缓存暂时超出预算。

- `hosts/<id>` 保存生成源码、可执行文件和元数据。构建标识使用 SHA-256 的前 128 位。输入一致的跨项目构建可复用同一宿主，仍由 Cargo 校验依赖变化。生成源码中的绝对路径（例如内嵌资源位置）可能使两个相似项目产生不同标识。
- 原生与 QuickJS 共享 `ruvis/cargo`，V8 使用 `v8-cargo`。Windows 跨盘时 V8 目标目录默认留在 Cargo 注册表所在盘，避免依赖创建符号链接的权限。`RUVUE_V8_TARGET_DIR` 可指定外部管理的编译目录。`info` 展示实际路径。
- `managedBytes` 统计可淘汰的宿主数据，硬链接失败时计入额外可执行文件副本。`logicalBytes` 汇总根目录文件大小，可能重复统计硬链接。共享依赖、编译器管理文件、外部目录和未纳管文件不计入软上限。`RUVUE_OUTPUT_DIR` 指定独立导出位置，请放在受管宿主目录之外。
- `prune` 按限制淘汰，`clean` 选择全部受管宿主，均保留共享依赖。手动维护前先关闭正在运行的 CLI 应用。检查 `skipped` 了解繁忙或无法识别的条目。加 `--dry-run` 预演，不删除文件。直接通过 Cargo 构建的项目仍使用各自的目标目录策略。
- 旧版 V8 缓存先用 `prune --legacy --dry-run` 核对，去掉 `--dry-run` 后清理当前根目录下 v8-cargo 中确认属于旧宿主的二进制、调试符号和编译单元。此操作要求旧版依赖记录与宿主名称匹配并能取得 Cargo 锁，不删除源码宿主和共享依赖。请先停止旧版工具。最近十分钟内更新依赖记录的旧宿主会跳过，以保护连续测试。
