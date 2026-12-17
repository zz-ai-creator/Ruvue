# Licensing and distribution

English · [简体中文](licensing.zh-CN.md)

The [full license](../LICENSE) controls. RAL-1.0 is a custom source-available license. It is a short name for this text. Use Cargo's `license-file` field. No SPDX identifier or OSI approval is claimed.

## Which terms apply?

- [ruvue 0.1.0-alpha.1](https://crates.io/crates/ruvue/0.1.0-alpha.1) and copies previously granted under MIT retain their [original terms](../licenses/MIT-legacy.txt). This includes the [earlier source tree](https://github.com/zz-ai-creator/Ruvue/tree/525e0228768ca464bba669aaf339b6f62247f5ed). No tag is added to an earlier MIT grant. The parser carries forward earlier code and its notice.
- Only material offered by an authorized holder in an edition expressly adopting RAL-1.0 is covered. A version number alone does not decide the terms. Preserve prior notices. Obtain authorization for contributions or keep them under their own compatible terms.
- RAL permits free use, modification, redistribution, paid sales and proprietary applications without royalties, GPLv3 adoption or disclosure of your own source. These permissions cover only the rights granted by the Project.

## Shipping a GUI

Any externally distributed GUI built using covered material for its interface needs attribution, even when the build tool is absent from the shipped application. This includes noncommercial and commercial, open and closed source, client deliveries, downloads and GUIs delivered to web users. Personal study, internal development and testing without external distribution are exempt from visible attribution. Merely running an application requires no action.

| Applicable project terms | Visible text |
|---|---|
| Ruvue | `#Ruvue` |
| Rufluent | `#Rufluent` |
| Both | `#Ruvue #Rufluent` |

Choose one clear, easily found location in About, a splash screen, settings, technical credits, the official application website or its public download page. No permanent watermark is required. Pass the attribution requirement to subsequent distributors. Non-GUI tools do not require a visible tag. Notice duties still apply to redistributed covered material.

## Code and packaging boundaries

| Artifact | Distribution check |
|---|---|
| Your application, data and designs | Choose your own terms. Compiling inputs does not transfer ownership. |
| Emitted Slint and other generated output | Review copied portions separately. The GUI tag condition remains even for output without copied Ruvue code. |
| Copied examples, Rust hosts, JavaScript bootstrap and linked runtimes | Preserve applicable copyright and full licenses with covered portions. Supply accessible legal notices with binaries. |
| CLI, compiler and library SDKs | Review API exposure and distribution rights before shipping, even if application source is private. |
| Slint-generated Rust, widgets, fonts, bundled libraries and native engine binaries | Determine the applicable upstream terms for each shipped component. RAL grants no rights in them. |

`ruvue new`, desktop builds and previews write `LICENSE-Ruvue.txt`, `MIT-legacy-Ruvue.txt` and `ATTRIBUTION-Ruvue.txt` beside their generated files. Include applicable notices when copying artifacts. The CLI does not set the application's own license, insert a badge into user interfaces, or assemble a complete third-party notice bundle. Standalone `emit` produces source only. Packagers must supply notices and select a visible attribution location independently.

## Slint and dependencies

The pinned Slint 1.19.1 packages declare alternatives including GPL-3.0-only, [Slint Royalty-free 2.0](https://github.com/slint-ui/slint/blob/v1.19.1/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md) and [Slint Software 3.0](https://github.com/slint-ui/slint/blob/v1.19.1/LICENSES/LicenseRef-Slint-Software-3.0.md). Check the actual version, use case and agreement. The royalty-free option has its own attribution methods and excludes embedded systems. RAL tags cannot replace those requirements.

Both named Slint alternatives restrict distribution of applications exposing even part of Slint's APIs. Ruvue keeps compiler types private but exposes component metadata, signatures and Slint generation through its registry and CLI. The generated application also compiles Slint code. Obtain clarification from the rights holder before distributing framework, SDK, compiler or host binaries with these interfaces. Review GPL compatibility separately if considering the GPL route. No blanket compatibility is asserted.

Inventory direct and transitive Cargo dependencies for each target and feature set, plus embedded resources and prebuilt binaries. Include applicable licenses and notices for QuickJS, rquickjs, V8, Rust bindings and other shipped components. A wrapper's license alone does not establish the rights to its native dependencies.
