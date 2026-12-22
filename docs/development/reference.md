# Maintaining the reference

[简体中文](reference.zh-CN.md) · [Docs](../README.md)

Use the CLI built from the same checkout. [The generator](../../tools/docs.py) reads CLI metadata and writes the capability manifest, paired reference pages and document indexes. Edit the generator or the source contract when generated output changes. Keep Rust and TypeScript examples aligned with the checked-in applications.

~~~sh
cargo build --locked -p ruvue-cli
python tools/docs.py target/debug/ruvue
~~~

Use the .exe suffix on Windows. [Documentation CI](../../.github/workflows/documentation.yml) checks generated output, examples and links.

## Content ownership

| Reader question | Maintain here | Evidence |
|---|---|---|
| How do I implement an interaction? | [Application guide](../guide/workflow.md) | Runnable `.rv` and scenario |
| Which interface, syntax and timing apply? | [Web APIs](../script-api.md), [language](../language.md), [Rust views](../native-views.md) | Matching CLI, declarations and behavior tests |
| Which elements, events and styles are supported? | [Elements](../reference/elements.md), [events](../reference/events.md), [CSS](../reference/css.md) | Regenerate from the capability contract |
| Who owns the implementation and checks? | [Ownership](../architecture/ownership.zh-CN.md), [verification](../verification.zh-CN.md) | Module boundaries and CI workflows |
| How does rendering compare with a browser? | [Compatibility](../compatibility/libraries.md) | Measurements, environment and screenshots from the same run |

The [document index](../archive.md) lists all pages. Refresh both indexes after adding or renaming pages. Link guides to contracts instead of copying member lists. Historical findings describe their recorded revisions. [doc_pages.py](../../tools/doc_pages.py) checks static content. The matching CLI and `tools/docs.py target/debug/ruvue --check` verify generated output.
