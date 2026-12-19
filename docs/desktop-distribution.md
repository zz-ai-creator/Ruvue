# Desktop distribution inventory

[Licensing and distribution](licensing.md) · [Performance methodology](performance.md)

Run this check against the generated host directory, before copying any files into an installer. Keep each engine and renderer in a separate, clean output directory. Use the same source revision, target, features and lockfile as the measured Release build. Keep the normal application and the diagnostic build separate.

```sh
python tools/performance/audit_desktop.py --binary "$APP" --engine quickjs --renderer software --out target/desktop-software.json
python tools/performance/audit_desktop.py --binary "$GPU_APP" --engine v8 --renderer gles --out target/desktop-gles.json
python -m unittest discover -s tools/performance -p "test_audit*.py"
```

Repeat with each measured engine and renderer combination. Set `--target` explicitly for cross builds. The binary must be adjacent to the generated `Cargo.toml`, `Cargo.lock` and `main.rs`. The command reads the target graph through locked offline Cargo metadata. Missing cached metadata or a stale lockfile prevents a valid report. Use trusted local build artifacts. Write the report outside the host directory.

## Reading the report

- `files` records relative file names, lengths and SHA-256 hashes, excluding the build lock. This includes generated build inputs. Keep those inputs for reproducibility and exclude them from a binary-only installer. The manifest can contain local paths.
- `packages` lists reachable dependencies with versions, declared licenses, license-file flags and native link identifiers. Development edges are excluded. A package reachable only through a build edge is marked `buildOnly`. Normal Cargo edges may include procedural macros. The graph alone cannot determine which upstream code or data is in the executable.
- `directImports` comes from MSVC `dumpbin /dependents` for the executable and local DLLs when available. The check does not start the application. Review delay loads, runtime library selection, externally installed prerequisites and transitive DLLs separately. Match the report's executable and DLL hashes against the tested binaries. Confirm the actual backend in the desktop trace.
- `fontFiles` covers recognized font files in the host directory. `embeddedSvgSites` counts generated SVG constructor occurrences. Inspect generated source, embedded data, asset provenance and any files added by the installer separately. `requestedFontStacks` lists simple literal family stacks in generated styles. This does not identify the fonts selected by the platform. A missing sidecar does not prove the absence of embedded content.
- A nonzero exit signals an incomplete inventory or a structural mismatch such as missing project notices, wrong engine, unexpected renderer or missing ANGLE files. A zero exit only establishes those checks. Resolve `review` and `missingLicenseMetadata` before a release decision.

## Packaging review

| Material | Evidence to retain |
| --- | --- |
| Generated host and runtime | Match `LICENSE-Ruvue.txt` and `LICENSE-Ruvis.txt` to their source notices. Include the applicable component library notices when shipping component code. Check icon and other upstream asset notices separately. |
| QuickJS and V8 | Inspect the selected bindings, bundled engine source or prebuilt archive, generated snapshots and bundled third-party code. Collect applicable notices for the exact build. |
| Windows GLES | Supply an architecture-compatible pair of `libEGL.dll` and `libGLESv2.dll` next to the executable. Record exact origin, version, hashes, accompanying license texts and dependency notices. Ruvis selects these files at runtime. The pair can be absent from the executable import table. |
| Fonts and images | Record the requested family stack and fallback behavior on a clean machine. Check rights separately before redistributing font files. Identify icons and SVG data supplied by libraries even when compiled into source. |
| Target system | Exercise the final staged package on a clean target. Check UCRT and Visual C++ runtime prerequisites from the actual imports, including any versioned runtime extensions. Check engine startup, actual adapter, first frame, keyboard, IME, accessibility and shutdown. Repeat after updates to the engine, renderer, DLLs, assets or installer. |

Keep the build inventory, applicable upstream notices and package-level verification together. An unresolved provenance or distribution question blocks the corresponding release.
