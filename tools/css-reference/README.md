# Independent CSS reference

This separate Cargo workspace runs Stylo 0.26 in a child process. Blitz supplies a static HTML document when a request asks for computed values. The CLI, compiler, runtime and renderer have no Cargo dependency on this tool. No Chrome process, JavaScript VM or network service is needed to run the checks.

## Build and use

From the Ruvue checkout, with Rust and Python 3.12 installed, run the following commands in PowerShell.

```powershell
cargo build --locked -p ruvue-cli
cargo build --locked --release --manifest-path tools/css-reference/Cargo.toml
$env:RUVUE_CSS_REFERENCE = (Resolve-Path tools/css-reference/target/release/css-reference.exe).Path
target/debug/ruvue.exe check tools/css-reference/sample.rv --fast --css-reference --json
python tools/css-reference/test_reference.py --cli target/debug/ruvue.exe
```

On Unix, omit the `.exe` suffix and export the absolute path to the tool. When overriding `CARGO_TARGET_DIR`, point the variable and the test script's `--exe` at the corresponding release binary. The CLI also recognizes a sibling executable next to itself. Only set the variable to a trusted executable.

## Compiler diagnostics

Use `ruvue check FILE --css-reference --json` for the usual check with additional CSS diagnostics. Add `--fast` to skip Cargo type checking. Without the opt-in flag the CLI never starts the helper. With the flag, tool failures and malformed or incomplete replies fail the check. An application with no sheets needs no subprocess.

The CLI sends one batch of plain CSS from inline style blocks, including scoped styles before rewriting, and the local CSS sources resolved by a successful compilation. Stylo parses import syntax without opening URLs. Referenced files are checked separately. If compilation stops early, only the entry and available diagnostic source can be inspected. The JSON report includes `cssReference.sheets`, top-level `rules`, Stylo `issues` and `skipped` files. Diagnostic `RV9103` reports a Stylo issue at a zero-based UTF-8 byte and one-based line and character column in the original file. `RV9104` indicates an unreadable component structure or unsupported style block syntax. `RV9105` identifies a helper or transport failure. The compiler keeps its own diagnostics. For example, `supports.rv` exercises syntax accepted by Stylo and rejected by Ruvue.

For batched advisory checks across the property and import suites, see [CSS regression preflight](../css-compat/README.md#optional-stylo-preflight).

## Static computed values

```powershell
python tools/css-reference/check.py tools/css-reference/example.json --actual tools/css-reference/example-actual.json
python tools/css-reference/check.py tools/css-reference/accepted.json --actual tools/css-reference/ruvue-actual.json
```

The executable accepts newline-delimited JSON on stdin and emits one JSON reply per request. Supply `css` for parsing. To compute values add `html`, `queries` and an optional `viewport` in CSS pixels, defaulting to 800 × 600. Inline imported sheets before querying. The tool reports import counts and parser diagnostics. The comparison script matches observations by selector, zero-based match index and property. It normalizes common 8-bit sRGB color forms. Other values use exact strings. Exit codes are 0 for success, 1 for differences or CSS diagnostics, and 2 for bad input or tool errors.

The 24 observations in `ruvue-actual.json` are a **frozen** capture of Ruvue panel backgrounds. The accepted fixture has 23 styled cases and one transparent control. The complete fixture adds the unsupported conditional rule, yielding one expected difference. CI also compares the current compiler’s IR directly with Stylo for the 18 statically resolved cases. The remaining six depend on runtime selector matching or a selected media breakpoint. Replace the observations with a fresh application capture for a renderer regression investigation.

The optional [workflow](../../.github/workflows/css-reference.yml) runs manually and on pull requests touching the reference tool, adapter or workflow. It leaves the main verification gates intact. Parsing alone cannot verify selector matching, computed values, runtime pseudo-classes, layout or pixels. Keep the existing browser and renderer verification for those cases.
