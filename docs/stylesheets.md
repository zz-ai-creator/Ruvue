# CSS sharing, cascade and component reuse

[Public modules](modules.md)

[简体中文](stylesheets.zh-CN.md) · [Element semantics](reference/elements.md) · [CSS Lite](css-lite.md)

The [typography comparison](#typography-verification) records outstanding raster differences.

## Resource resolution

The compiler resolves all four import kinds and image references from the declaring file. It checks package ownership, export visibility and the requested file type.

| Import kind | Example | Public entry |
|---|---|---|
| Cargo library | `import { Tile as Card } from "kit"` | Static component index specified by exports |
| Component | `import Local from "@/Local.vue"` | .rv or .vue file, named exports across packages |
| Script | `import { label } from "kit/labels.ts"` | scripts for .ts and .js |
| Stylesheet | `import "kit/theme.css"` or `@import "kit/theme.css";` | styles for .css |

A provider can declare these public names and package-local aliases in Cargo.toml.

```toml
[package.metadata.ruvue]
exports = "src/index.ts"

[package.metadata.ruvue.alias]
ui = "src/components"

[package.metadata.ruvue.scripts]
"labels.ts" = "src/labels.ts"

[package.metadata.ruvue.styles]
"theme.css" = "src/theme.css"

[package.metadata.ruvue.images]
"mark.svg" = "assets/mark.svg"
```

- Resolve `./` and `../` relative to the declaring file. CSS also accepts adjacent filenames. `@/` defaults to src and can be set with the `"@"` alias. `@assets/` uses assets.root, defaulting to assets. Both `ui/` and `@ui/` are valid custom prefixes. References with ambiguous dependency and alias names fail.
- Use the direct Cargo dependency key. Providers resolve internal references against their own configuration. Use forward slashes and explicit file extensions. Absolute paths, escapes and symlinks outside the package are rejected. Standalone input uses the closest Cargo package or entry directory. Custom configuration requires project mode.
- Script helpers support static named and default imports, exported functions and constants, and nested imports. Call helpers in setup and expose values to templates through ref or computed. Each setup deduplicates canonical module paths and rejects cycles. Side-effect scripts without exports retain the shared setup scope. Type annotations and interfaces are erased. Type checking, full ESM semantics, npm search, namespace imports, dynamic loading and cyclic modules are outside this subset.
- CSS side-effect imports in setup apply globally before style blocks. Import inside a scoped block for component isolation. Images accept `<img src="kit/mark.svg" alt="Mark" />`. Dynamic images use a finite build-time table of sibling files, alias and asset directories and public dependency images. Image loaders handle URLs.

## Usage

Export named stylesheets in the component package's Cargo.toml. Consumers use the Cargo dependency alias.

```toml
[package.metadata.ruvue.styles]
"theme.css" = "src/theme.css"
```

```vue
<style>
@import "kit/theme.css";
:root { --accent: #117755; }
</style>
<style scoped>
button { height: 32px; }
.toolbar .action:hover { background: var(--accent, #334455); }
</style>
```

- Multiple blocks retain their order. Unscoped styles apply globally. Both src and quoted @import use the enclosing scope. Place imports before ordinary rules and end them with semicolons. Network access, path escapes and cycles are rejected. Standalone files use the nearest Cargo root or the component directory when there is no package.
- Element defaults come first. Compare class and state count, then element count, then source order. Within one importance level, inline styles win over stylesheet rules. Scope adds no specificity. Caller and component share a single root, with the caller winning ties. Slots retain their declaring scope.
- Use literal style attributes and string, object or array bindings. A class string selects from rules in the declaring component. Each node supports up to eight local conditions. Object keys must be static. Finite literals and conditional branches accept CSS Lite declarations including custom properties. Runtime strings use the [dynamic property subset](css-scope.md). Null removes an override and restores the lower value.
- Custom properties compute before inheritance. Missing and cyclic tokens use var() fallback. An unresolved use without a fallback is an error.
- Inspect transitive inputs with `ruvue context`. See the [package example](../examples/source-packages/reader/src/App.rv) and [cascade fixture](../tools/fixtures/cascade/App.rv). Follow the [browser setup](css-parity.md) and run `python tools/cascade-parity.py --cli ruvue` for two engines, two themes, two scales and four states. Each state retains five reference frames and difference images.

## Scoped selectors and layers

```vue
<style scoped>
@layer defaults, application;
@import "./base.css" layer(defaults);
@layer application {
  .toolbar :deep(.title) { font-weight: 600; }
  :global(.notice) { color: #0066aa !important; }
}
</style>
```

- Use one selector per escape. A terminal `:deep()` crosses into strict descendants of the local prefix. Without a prefix it requires an ancestor in the declaring scope. `:global()` occupies a complete selector branch. Nested escapes, lists inside an escape and escapes outside scoped stylesheets are errors.
- Named layers accept order statements, reopened blocks, dotted names, nested blocks and named imports. First appearance across the expanded graph fixes order. Later layers win normal ties across layers regardless of specificity. Direct rules follow sublayers and unlayered rules follow named layers. Important declarations reverse this order. Important inline declarations win over important stylesheet rules. No anonymous layers or CSS-wide revert operations.
- Apply `!important` to declarations in stylesheets or literal inline styles. Runtime scalar bindings remain normal priority. The selected variant protects important properties when the runtime applies live values. Importance does not propagate through inheritance.
- Syntax caching uses exact source text and byte offset per compiler thread, capped at 128 entries, 1 MiB of source and 8192 rules plus declarations. File resolution and reads still run. A new process starts cold. Each component module is parsed once within an expansion. Each instance retains its own bindings. Repeated external rules are collapsed at their last occurrence within the same scope and layer after collecting the layer order. The compiler still traverses the component graph and lowers the document on each build.

## Typography verification

The [example](../examples/typography/App.rv) uses one TypeLine template with slot projection. The 17 thin wrappers attach a preset class and preserve named exports through index.ts. A typed variant would centralize selection but change the named import contract. A re-export alias alone cannot bind a different default class. Thin wrappers use existing imports, class and style fallthrough and add no extra layout box. Use text-align and white-space on the instance for alignment and wrapping. [One.rv](../examples/typography/One.rv) exercises a single preset. [Overrides.rv](../examples/typography/Overrides.rv) checks wrapping, no-wrap, right alignment and isolation from the next instance on both engines at both scales.

```sh
cargo build --locked -p ruvue-cli
cargo run --locked -p ruvue-backend-ruvis --example style_bench -- examples/typography/One.rv examples/typography/App.rv --edits
python tools/typography-packages.py
python tools/cascade-parity.py --cli target/debug/ruvue
python tools/typography-parity.py
```

Follow the [browser setup](css-parity.md). The package matrix runs both engines in shared and compiled hosts against local, packaged and temporary Git sources. All 12 combinations passed, including restoring a dynamic width after an important rule stops matching.

Five alternating pairs of debug builds used identical inputs. Each process measured one first compilation and 30 repeats per entry, including development IR serialization. The table shows medians across processes in milliseconds. These measurements exclude Cargo compilation and host startup.

| Entry | P50 before / after | P95 before / after | IR bytes before / after |
| --- | --- | --- | --- |
| One | 4.863 / 4.771 | 5.081 / 5.537 | 36,304 / 36,304 |
| All | 65.616 / 37.743 | 67.787 / 39.760 | 123,110 / 123,110 |

The final layered example produced 36,330 and 123,232 bytes. Thirty different edits to the first font size took 38.906 ms P50 and 40.892 ms P95. Each edit parsed one changed sheet. All 480 sibling style comparisons were equal. Cached source grew from 1,624 to 39,364 bytes. This checks output stability and syntax reuse, not subtree execution counts. The single-preset P95 increased in the paired run.

The original cascade matrix passed 32/32 strict frames. The typography test retained five stable Chrome captures for each state, checked 136 initial text boxes and 408 style assertions across QuickJS and V8. All matched. Only 6/24 full frames matched exactly. Both engines recorded the same different-pixel counts for initial, selected and restored states.

| Theme | 1× | 2× |
| --- | --- | --- |
| Light | 0 / 0 / 0 | 3315 / 3315 / 3315 |
| Dark | 474 / 474 / 474 | 4741 / 4685 / 4741 |

The initial and restored images matched plain native elements with the same computed values in all 16 comparisons. Light 2× differences were confined to Display. Dark 1× had a maximum channel delta of one. The typography command returns failure on any difference and preserves evidence under `target/typography`.
