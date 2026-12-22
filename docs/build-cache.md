# Build cache and development hosts

[简体中文](build-cache.zh-CN.md)

## Storage and lifecycle

Move CLI-generated hosts out of individual projects into a per-user cache. Keep the Cargo dependency pool separate from disposable applications. Track last use, engine, profile, identity and charged bytes per host. Enforce age and a soft byte budget by evicting the oldest eligible hosts first. A build or run holds a shared lease through the child process. Maintenance needs exclusive access and must skip busy caches. Keep explicit exports, user projects and registry sources outside eviction.

## Reuse

Share Cargo dependencies across projects. Generate deterministic hosts from compiled input, dependency locations, assets, engine, renderer, execution mode and profile. Use Cargo freshness checks for transitive dependencies and toolchain changes. Avoid incremental state and debug symbols for disposable hosts. Reuse binaries without duplicating payloads where possible. Verify repeat runs, input invalidation, cross-project reuse, both engines, eviction and contention.

## Shared development host

A compatible development host can load a new view without recompiling the executable. The view carries template data, styles, bindings and resource references. The [RVUI codec](../crates/ruvue-view/src/binary.rs) defines the binary format and IR version. Regenerate incompatible documents with the matching CLI. Host reuse and [stateful watch updates](guide/reload.md) have different lifetimes.

- `RUVUE_DEV_HOST=auto` is the default. Named grid lines, spans and template areas run on the shared host. Native extensions, unsupported expressions and documents over 128 MiB select specialized compilation. Check `fallbackReason` in the JSON result.
- Use `required` for strict development tests or `off` to compare with a specialized host. JSON exposes `execution` and, for shared hosts, `irBytes`. The shared `executable` requires the private document protocol.
- Inspection and desktop hosts are separate, as are engines and renderers. Cargo checks freshness on reuse. Changes to templates, CSS and scripts within a compatible configuration skip Rust compilation and linking. `build`, `--release`, explicit `RUVUE_OUTPUT_DIR` exports and direct Cargo builds retain the standalone compilation path.

## Using the cache

Run `ruvue cache info` to locate the optional configuration. By default this is `%LOCALAPPDATA%/Ruvue/config.toml` on Windows and `$XDG_CACHE_HOME/Ruvue/config.toml` or `~/.cache/Ruvue/config.toml` elsewhere. Override the file with `RUVUE_CONFIG`. The default cache root is the platform cache directory above. A relative directory resolves against the configuration file. `RUVUE_CACHE_DIR` takes precedence.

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

Size accepts integer B, KB, MB, GB, MiB or GiB. Age accepts integer seconds, minutes, hours or days with s, m, h or d. The default budget is 10 GB and the default maximum idle period is seven days. Automatic pruning runs before host builds when the cache is idle and protects the requested host. The most recent build can take the pool over budget until a later sweep.

- `hosts/<id>` contains generated sources, the executable and per-host metadata. The first 128 bits of SHA-256 identify the build inputs. Cargo still checks freshness. Matching inputs can reuse a host across projects. Absolute paths in generated code, including embedded resources, can distinguish otherwise similar projects.
- `ruvis/cargo` is shared by native and QuickJS CLI builds. `v8-cargo` holds V8 artifacts. On Windows a cross-drive configuration keeps the V8 target on the Cargo registry drive to avoid privileged symlink creation. `RUVUE_V8_TARGET_DIR` explicitly selects an externally managed target. The effective paths are reported by `info`.
- `managedBytes` counts the disposable host payload including a separate executable copy when hard linking fails. `logicalBytes` sums files below the root and can count hard links several times. Dependency libraries, compiler bookkeeping, external targets and unmanaged files are outside the soft budget. An explicit `RUVUE_OUTPUT_DIR` receives a standalone export outside normal host eviction. Keep exports separate from managed host directories.
- `prune` applies the configured limits. `clean` selects every managed host. Both leave dependency pools available. Close active CLI sessions before manual maintenance. Read `skipped` for busy or unrecognized entries. A dry run reports the selection without removing files. Direct Cargo projects retain their own target policy.
- For old V8 caches, inspect `prune --legacy --dry-run` first. Remove `--dry-run` to reclaim old generated binaries, debug symbols and associated Cargo units under the selected root's v8-cargo directory. This separate operation requires matching legacy dep-info and available Cargo locks. It preserves source hosts and dependencies. Stop older tools first. Units touched in the last ten minutes are skipped to protect ongoing test sequences.
