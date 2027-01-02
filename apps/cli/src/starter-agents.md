# Ruvue UI-first workflow

## Architecture and review

1. Build the smallest usable UI first, including its interactions. For updates and fixes aim for zero Rust compilation, linking or host restarts after launch.
2. Keep `.rv` scripts focused on reactivity. If a rule applies independently of the screen, put it in a testable business module. Keep presentation helpers local.

Review both rules for each change. Explain any necessary native rebuild and report actual verification. A fingerprint alone cannot prove zero compiler invocations.

## API scope

Use `ruvue api lite --json` for the member and event inventory. Query `ruvue api event.input --json` for dispatch and target evidence. WebRef names and payload matches never grant access. Read `ruvue capabilities --json` and its `liteContract` before generating UI calls. Web IDL Lite and Electron Lite are presentation-only subsets. Never infer support from browser or Electron APIs. Check exact native signatures with `ruvue api native --json` and validate a reviewed call with `ruvue api native.Document.getElementById --arguments '["editor"]' --json`. Only `decision=allow` validates those arguments for that existing native binding. It does not release a Lite path. Use application Rust libraries for non-UI tasks.

## Editing

- Read the entry in Cargo.toml and its state, actions and bindings. Preserve the script language and engine.
- Before editing, run `ruvue check --ui --json`. Save `hostFingerprint`. Use `ruvue inspect TAG --json` for native capabilities.
- Keep .rv scripts focused on UI state, derived display values and event handlers. Put pricing, validation rules, storage and I/O in independently testable modules. Use ordinary Rust dependencies for shared business logic. Keep getters pure.
- For a visual change, edit the .rv template and CSS first. Reuse existing actions, keys, models and accessible names. Keep a single `ruvue run --watch` session open. Initial launch may build the host.
- After saving, run `ruvue check --ui --expect-host HASH --json` with the baseline hash. Check diagnostics and verify the live window, focus, edits and behavior. A matching host checks generated source only. Native dependencies, external Rust files and build settings need separate review.
- Avoid Cargo, prepare, build or relaunch on each UI save. For new behavior implement real state and actions, then run a full `ruvue check` and `ruvue test`. Rust changes require a deliberate rebuild. Never replace missing logic with static output.
