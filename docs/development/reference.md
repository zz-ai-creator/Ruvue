# Maintaining the reference

[简体中文](reference.zh-CN.md) · [Docs](../README.md)

Use the CLI built from the same checkout. [The generator](../../tools/docs.py) reads CLI metadata and writes the capability manifest, paired reference pages and document indexes. Edit the generator or the source contract when generated output changes. Keep Rust and TypeScript examples aligned with the checked-in applications.

~~~sh
cargo build --locked -p ruvue-cli
python tools/docs.py target/debug/ruvue
~~~

Use the .exe suffix on Windows. [Documentation CI](../../.github/workflows/documentation.yml) checks generated output, examples and links.
