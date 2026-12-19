# Ruvue

Open a .rv or .ruvue document and click the preview icon in the editor title,
or run **Ruvue: Open Design Preview to the Side**. The panel follows that
document, including unsaved edits, after a 150 ms pause. Close it to stop.
If another extension overrides the file association, select Ruvue as the language.
.vue associations are unchanged.

## Design preview

Window dimensions include padding and borders. Content and form elements use
Chromium box sizing and overflow defaults. To preserve fixed outer dimensions
on older panels, declare `box-sizing: border-box` and explicitly set
`overflow: hidden` where clipping is required.

The extension converts the template, inline styles and local <style src="./file.css"> blocks to HTML and CSS.
No project scripts run. No CLI, Ruvis, server or additional installation is needed.
Webview scripts and forms are disabled. Changes confined to script bodies leave
the rendered page intact.

- Interpolations remain literal. Conditional branches appear together and loops
  show one copy. Events, bindings and model expressions are ignored.
- Local component files expand recursively. Supported references are static
  default imports such as `import Card from "./Card.rv"` (including aliases,
  ../ and @/ under src), and sibling Rust views such as `use crate::views::Entry;`.
  Only reference declarations are scanned. No script code is evaluated.
- Each child uses a declarative shadow root for its template and local CSS,
  including default slots, named slots and fallback content. Child styles are
  isolated even without scoped. Edits to open child documents update the
  parent preview before saving. Disk changes are watched too.
- References stay within the local workspace folder or, for standalone files,
  the starting file's directory. Missing, cyclic and package imports fall back
  to static children or a label. Expansion is bounded to 24 active components,
  128 files and a size budget. Remote CSS, CSS @import, dynamic props, package exports,
  native widgets and cross-component selectors are not resolved.
- Static image sources support relative PNG, JPEG, WebP, GIF and AVIF paths in
  the component directory and its subdirectories. CSS URLs are not rewritten.
- Chromium layout, fonts and browser controls approximate the native result.
  A missing template keeps the last rendered view until a template returns.

Local CSS files follow the same workspace boundary as child components.
They load in declaration order and reflect unsaved edits. Static data-* attributes
are preserved for theme selectors. Missing stylesheets are listed in the preview.
For the CSS Gallery, prepare the vendor directory as described in examples/css-gallery.

## Syntax highlighting

Template tags, directives, slots and interpolations use theme colors.
Scripts default to JavaScript. Put lang="rust" or lang="ts" on the opening
script line to switch languages. CSS Lite uses the built-in CSS grammar.

## Install and develop

Run "Extensions: Install from VSIX..." and choose ruvue-syntax-0.3.4.vsix.
To build from editors/vscode with Node.js and npm:

    npm ci
    npm test
    node test.cjs "<absolute path to VS Code resources/app/extensions>"
    npm run build
    npx @vscode/vsce@3 package --no-dependencies

Launch VS Code with --extensionDevelopmentPath pointing at this directory.
Open examples/rust-tasks/App.rv, open the preview, edit the Reverse label
and change the .app background without saving. Both should update.
