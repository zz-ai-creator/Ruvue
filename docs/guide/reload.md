# Live updates and recovery

[简体中文](reload.zh-CN.md) · [Docs](../README.md)

## Long-term architecture principles

1. **Build the interactive UI first.** Start with the smallest usable screen using existing state and actions. For updates and fixes, check templates, bindings and CSS first. Aim for zero Rust compilation, linking and host restarts after launch. When a native capability is missing, implement the contract and verify the build.
2. **Keep `.rv` scripts focused on reactivity.** Keep state, display calculations and event handlers local. Ask whether a rule would still apply without the screen. Formatting a price belongs in the view. Free shipping eligibility belongs in the business module. Delegate storage, networking and authorization to independently testable services.

During development and review, report the interactions verified and why any rebuild was needed. Matching fingerprints alone cannot prove compiler counts.

```sh
ruvue run examples/rust-counter/Tags.rv --watch
ruvue preview examples/languages/TypeScript.rv --engine quickjs --watch
```

Run one command at a time. Wait for the first interactive frame. Change a label or a scoped CSS rule, then save. A compatible host applies a new view document without Rust compilation, linking or replacement. A stable component identity and key retain state. Removing an instance or changing its identity can reset it.

Changing a supported script setup remounts affected instances. A root setup edit resets root state. A rejected update leaves the old view usable. Fix the diagnostic and save again. External I/O and shared VM globals cannot be rolled back. A Rust edit, a new native dependency, registry changes or an engine change require an explicit restart. Ordinary Cargo execution has no watcher.

[Method and measured latency](platforms.md) · [Supported native views](../native-views.md)

## Try four saves

| Save in watch mode | Check |
|---|---|
| Change a scoped color after incrementing | The compatible host keeps the count and process. |
| Break the template closing tag | Read the diagnostic. The last valid view remains interactive. Restore the tag. |
| Change a TS or JS setup initializer | Affected instances remount. Check the new initial value. A compatible mixed host preserves unaffected Rust state. |
| Change a Rust method or native dependency | Stop and rerun the command to rebuild. |

Try the [JS recorder](../../examples/recorder-js/Recorder.rv) and the [TS parent with Rust child](../../apps/cli/tests/fixtures/rust/mixed/App.rv). For mixed inputs check `rustView.scriptAdapter` and `rustView.mixedWatch` before choosing QuickJS or V8. A pure Rust event calls a native action without a JS VM.

## Edit the UI first and keep the host running

`ruvue new` generates an `AGENTS.md` for coding agents. `ruvue init` leaves existing project instructions alone. Open two terminals in the [shipping example](../../examples/shipping/src/App.rv) directory. Run `ruvue run --watch` in one and wait for the first frame. In the other, use PowerShell.

```powershell
$before = ruvue check --ui --json | ConvertFrom-Json
if (!$before.ok) { throw "Invalid baseline" }
# Items -> Quantity, gap: 12px -> 16px
ruvue check --ui --expect-host $before.hostFingerprint --json
```

Click Add item once before editing. Check that the window still shows 2 items and Delivery $0.00 after saving. Review visible-name assertions when changing copy. Restore the example and run `ruvue test`.

- `hostMatches: true` means the generated development host source, engine and renderer match. `viewFingerprint` identifies the view document. A mismatch returns `RV9017` and a nonzero exit code. Keep the baseline and review changes before restarting.
- This check skips host builds. Cargo projects may query metadata and compiler versions. `nativeChecked: false` means Rust type checking was skipped. No scripts execute and no live window is inspected. Review external dependencies, native files and build settings separately. Use one development app without native extensions or shared textures.
- Keep reactive quantity, display text and handlers in the component. Put prices and thresholds in [rates](../../examples/shipping/rates/src/lib.rs). Keep getters pure. Call storage and network services from actions or tasks. Longer UI logic can use an [external Rust script](../../examples/rust-app/src/Counter.rv). Editing that script still requires compilation.
- After business changes run `cargo test -p rates`, `ruvue check` and `ruvue test`, then restart the host. Internal dependency changes can leave the host fingerprint unchanged.
