# Ruvis live Inspector provider

Windows desktop debug builds can opt into the Ruvue provider using a local
Ruvis checkout with inspector-live and inspector-provider revision 1. The
CLI accepts Ruvis 0.2.4 and 0.2.5. The default registry pin stays unchanged.
The instrumented executable requires a matching generated view. Rebuild
after edits. The provider is intended for local development on trusted
projects. It does not enable screenshot capture.

## Reproduce

Run in PowerShell 7 from the repository root, using the matching CLI.
The optional RUVUE_INSPECTOR_CLIENT points to the native Inspector for a
second check against the stream client. Python uses the test utilities
from the Ruvis checkout. Leave the desktop available for pointer input.

~~~powershell
$env:RUVIS_PATH = (Resolve-Path ../Ruvis).Path
$env:RUVUE_DEV_ROOT = "$PWD"
$env:RUVUE_CACHE_DIR = "$PWD/target/live/cache"
$env:RUVUE_INSPECTOR_CLIENT = "$env:RUVIS_PATH/target/native/ruvis-inspector.exe"
cargo build -p ruvue-cli --locked
New-Item -ItemType Directory -Force target/live | Out-Null
Copy-Item tools/m38/CounterRow.rv target/live/
(Get-Content tools/m38/Window.rv -Raw).Replace('id="results"', 'id="results" windowing="fixed"') |
    Set-Content target/live/Window.rv -Encoding utf8NoBOM
$env:RUVUE_INSPECTOR_BUILD = "1"
target/debug/ruvue.exe build target/live/Window.rv --engine native --json >target/live/build.json
target/debug/ruvue.exe build examples/counter/Counter.rv --engine quickjs --json >target/live/ts.json
Remove-Item Env:RUVUE_INSPECTOR_BUILD
python tools/inspector-provider.py target/live/build.json
python tools/inspector-provider.py target/live/ts.json --counter
~~~

The launcher creates a first-instance, local-only Windows named pipe
`\\.\pipe\ruvue-inspector-<nonce>` using 16 random bytes encoded as 32 hex
characters. Only the nonce goes in RUVUE_INSPECTOR_PIPE. The first scene
that opens the pipe sends a single credential line. The launcher feeds it
to the client through private stdin. Keep this channel private and discard
the credential on exit. Without the pipe the host does not start a listener.
Release builds reject inspector opt-in.

## Data boundaries

The host publishes the current mounted projection after successful sync.
The backend deduplicates identical reports. Elements use mount instance IDs,
logical parents and real native IDs. Anonymous descendants attach to their
nearest logical element. IDs change on remount. An oversized or rejected
report clears the provider without stopping the application.

Styles list lowered layout keys and inline property names. Computed values
are selected variant opacity and z-index, excluding known inline overrides.
Color inheritance identifies direct parent edges with no local color or
inline color. This is a partial description of style inputs. It does not
trace selector origins, animation samples or final composited pixels.

For Rust binding plans, component roots retain their expansion sites.
Module and field ordinals replace user names. Props and state describe
field types only. Dependencies list possible expression reads, including
conditional branches and nested list columns. They do not identify which
branch ran. Script hosts without a matching plan omit this metadata.

Each mounted component retains its latest observed projection update.
The sequence advances for a changed batch. Fields describe differences in
host text, label, state, validation, read-only status, style or new mounts.
They do not identify internal script assignments. The initial snapshot has
no history. Idle syncs retain the record and unmounted instances drop it.
No row keys, model values, text or script expressions are exported.

## Optional source locations

Set RUVUE_INSPECTOR_SOURCE_ROOT to an explicit absolute project directory
when building the debug inspector host. For the example above, set it to
(Resolve-Path target/live).Path before building and add --depth to the
Window test. The client must separately authorize a source root before
opening files. The provider never launches an editor.

Only verified .rv locations within the canonical root are emitted. Line
and Unicode character column start at one. A component points to its
definition root. Matched declarations identify successful same-module
lowering inputs, including overridden declarations. External sheets and
unverified locations are omitted. File names become visible to the client
and in saved reports. Unset the variable and rebuild to omit locations.
