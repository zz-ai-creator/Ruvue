# Rust workbench

The desk imports Counter, Field, Review and Board from a separate Rust crate.
Board owns 100 keyed TaskRow instances. The row type stays private to the kit.
The desk owns the shared value, the rejected-write count and the conditional counter.

Build the CLI from the repository root and put `ruvue` on PATH. From this directory run

```sh
(cd kit && ruvue prepare)
(cd desk && ruvue prepare && ruvue test --engine native)
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p workbench-desk
```

The kit must be prepared first because its Rust entry includes the generated
factory exports. Run prepare again for changed scripts or public contracts.
The normal dependency graph can be inspected with `cargo tree --locked -e normal`.

## What to try

* Increment both counters and hide B. Showing B again resets B and preserves A.
* Type into Name and use undo/redo. The Rejected field reports each attempted
  change while retaining the title. Tab skips Disabled.
* Open Review and then Confirm. Escape and an inner backdrop click both restore
  focus to Confirm. Clicking the outer backdrop clears focus.
* Finish and queue Task 1, reverse, then reverse again. Completion and the check
  count belong to the key. Restore a removed task before its timer expires and
  the old callback cannot increment the replacement row.

From the repository root, run `python tools/check-rust-workbench.py PATH_TO_CLI NEW_OUTPUT_DIR`
with a CLI supporting both QuickJS and V8. The tool copies this workspace,
replaces only the parent script, and compares each consumer with the native
baseline at both scales and themes. It records the initial tree, the full
scenario result and six PNGs per case. This checks parity within Ruvue.
It does not measure presentation latency or establish a browser pixel baseline.
