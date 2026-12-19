const { parseDocument } = require('htmlparser2')

// Keep Ruvue tag names where possible so type selectors still work.
const tags = new Set(('window text scroll div span section main header footer article aside nav ' +
  'button input textarea select option label img progress meter ul ol li p strong em small h1 h2 h3 h4 h5 h6 br hr a form').split(' '))
const omit = new Set(['script', 'style', 'iframe', 'object', 'embed', 'svg', 'math', 'link', 'meta', 'base'])
const attributes = new Set(('class id style title placeholder value disabled readonly checked selected multiple ' +
  'rows cols min max step alt maxlength').split(' '))
const voidTags = new Set(['img', 'input', 'br', 'hr'])
const escape = value => value.replaceAll('&', '&amp;').replaceAll('<', '&lt;')
  .replaceAll('>', '&gt;').replaceAll('"', '&quot;')

// Only Ruvue's static currentColor path subset. Do not copy SVG markup,
// event handlers, URLs, foreign content or animation from the source.
function staticIcon(node) {
  const { viewbox, id, class: cls } = node.attribs
  if (!viewbox || !/^[0-9.,+eE\s-]+$/.test(viewbox)) return ''
  const paths = node.children.filter(n => n.type === 'tag')
  if (!paths.length || !paths.every(n => n.name === 'path' && n.attribs.fill === 'currentColor' &&
      n.attribs.d && /^[MmLlHhVvCcSsQqTtAaZz0-9+eE.,\s-]+$/.test(n.attribs.d))) return ''
  const attrs = (id ? ' id="' + escape(id) + '"' : '') + (cls ? ' class="' + escape(cls) + '"' : '')
  return '<svg viewBox="' + viewbox + '"' + attrs + '>' +
    paths.map(n => '<path fill="currentColor" d="' + n.attribs.d + '"/>').join('') + '</svg>'
}

function renderNode(node, component, state, depth = 0) {
  if (++state.nodes > 25000 || depth > 128) return ''
  if (node.type === 'text') return escape(node.data)
  if (node.type === 'tag' && node.name === 'svg') return staticIcon(node)
  if (node.type !== 'tag' || omit.has(node.name)) return ''
  const children = () => node.children.map(child => renderNode(child, component, state, depth + 1)).join('')
  if (node.name === 'template') {
    const slot = Object.keys(node.attribs).find(key => /^(#|v-slot:)/.test(key))
    const name = slot?.replace(/^(#|v-slot:)/, '')
    if (!name || name === 'default') return children()
    return `<span slot="${escape(name)}" style="display:contents">${children()}</span>`
  }
  if (node.name === 'slot') {
    const name = escape(node.attribs.name || '')
    return `<slot name="${name}">${children()}</slot>`
  }
  const child = component.imports.get(node.name)
  if (child?.template && !state.active.has(child) && state.active.size < 24 &&
      (state.bytes += child.size) <= 4000000) {
    state.active.add(child)
    const content = renderNode(child.template, child, state, depth + 1)
    state.active.delete(child)
    const host = escape(node.attribs.class || '')
    const light = node.children.filter(n => n.type !== 'text' || n.data.trim())
      .map(n => renderNode(n, component, state, depth + 1)).join('')
    return `<rv-component class="${host}" style="display:contents"><template shadowrootmode="open"><style>
      window { box-sizing:border-box } window,scroll { display:block } scroll { overflow:auto }
      a[data-link] { color:#0000ee; text-decoration:underline }
      ${child.css}</style>${content}</template>${light}</rv-component>`
  }
  const tag = tags.has(node.name) ? node.name : 'div'
  const props = node.attribs
  let attrs = tag === 'a' && props.href ? ' data-link' : ''
  let dimensions = ''
  for (const [key, value] of Object.entries(props)) {
    if (key === 'width' || key === 'height') {
      if (/^\d+(?:\.\d+)?(?:px|%|rem|em|vw|vh)?$/.test(value)) {
        dimensions += key + ':' + value + (/\d$/.test(value) ? 'px' : '') + ';'
      }
    } else if (key === 'src' && tag === 'img') {
      const uri = state.imageUri(value, component.file)
      if (uri) attrs += ' src="' + escape(uri) + '"'
    } else if (key === 'type' && tag === 'input' && /^(text|number|checkbox|radio|range|password|search)$/.test(value)) {
      attrs += ' type="' + value + '"'
    } else if ((attributes.has(key) && key !== 'style') || /^data-[a-z0-9_-]+$/.test(key)) {
      attrs += ' ' + key + '="' + escape(value) + '"'
    }
  }
  const style = dimensions + (props.style || '')
  if (style) attrs += ' style="' + escape(style) + '"'
  const open = '<' + tag + attrs + '>'
  if (voidTags.has(tag)) return open
  return open + (children() || escape(props.label || '')) + '</' + tag + '>'
}

// Keep selectors and range comparisons intact, but never close the raw HTML
// style element from CSS content. Separate blocks keep independent parse errors.
function styleText(styles) {
  return styles.map(({ content }) => content.replace(/<(?=\/style)/gi, '\\3c '))
    .join('</style>\n<style>')
}

function parseComponent(source, file) {
  const blocks = parseDocument(source, { recognizeSelfClosing: true }).children
  const text = block => block.children.map(child => child.data || '').join('')
  const template = blocks.find(node => node.name === 'template')
  const styles = blocks.filter(node => node.name === 'style').map(block => ({
    src: block.attribs.src, content: text(block)
  }))
  const css = styleText(styles)
  const refs = new Map()
  // Only static paths are used. Never evaluate expressions or load JS modules.
  for (const block of blocks.filter(node => node.name === 'script')) {
    const script = text(block)
    if (block.attribs.lang === 'rust') {
      for (const [, name, alias] of script.matchAll(/^\s*use\s+crate::views::(\w+)(?:\s+as\s+(\w+))?\s*;/gm)) {
        refs.set((alias || name).toLowerCase(), './' + name + '.rv')
      }
    } else {
      for (const [, name, , src] of script.matchAll(/(?:^|;)[ \t]*import\s+([\w$]+)\s+from\s*(["'])((?:\.{1,2}|@)\/[^"'\r\n]+\.(?:rv|ruvue|vue))\2/gm)) {
        refs.set(name.toLowerCase(), src)
      }
    }
  }
  return { file, template, styles, css, refs, imports: new Map(), size: source.length }
}

async function previewTree(source, file, resolve, read, imageUri, imageSource, focusRing) {
  const root = parseComponent(source, file)
  const cache = new Map([[file, root]])
  const sheets = new Map()
  const missing = new Set()
  let bytes = 0
  // Iterate in insertion order so cycles never await their own promises.
  for (const component of cache.values()) {
    if (!component?.template) continue
    for (const block of component.styles) {
      if (block.src === undefined) continue
      const src = block.src.trim()
      const id = /\.css$/i.test(src) && !/^[\/]|[\\:\0?#]/.test(src) && resolve(component.file, src)
      if (id && !sheets.has(id) && cache.size + sheets.size < 128 && bytes < 4000000) {
        const content = await read(id)
        bytes += content?.length || 0
        sheets.set(id, bytes <= 4000000 ? content : undefined)
      }
      const content = sheets.get(id)
      if (content === undefined) missing.add(src)
      block.content = content ?? ''
      component.size += block.content.length
    }
    component.css = styleText(component.styles)
    if (!component.refs.size) continue
    const pending = [component.template]
    while (pending.length) {
      const node = pending.pop()
      for (const child of node.children || []) pending.push(child)
      const src = component.refs.get(node.name)
      if (!src || component.imports.has(node.name)) continue
      const id = resolve(component.file, src)
      if (!id) continue
      if (!cache.has(id)) {
        if (cache.size + sheets.size >= 128 || bytes >= 4000000) continue
        const content = await read(id)
        bytes += content?.length || 0
        cache.set(id, content && bytes <= 4000000 ? parseComponent(content, id) : null)
      }
      component.imports.set(node.name, cache.get(id))
    }
  }
  return documentHtml(root, imageUri, imageSource, focusRing, missing)
}

function preview(source, imageUri, imageSource) {
  return documentHtml(parseComponent(source), imageUri, imageSource)
}

function documentHtml(component, imageUri = () => '', imageSource = "'none'", focusRing = '', missing = new Set()) {
  if (!component.template) return null
  const state = { imageUri, active: new Set([component]), nodes: 0, bytes: 0 }
  const notice = missing.size ? '<div role="alert">Cannot load preview CSS: ' +
    [...missing].map(escape).join(', ') + '</div>' : ''
  const body = notice + renderNode(component.template, component, state)
  // Never interpolate source markup into the document. Restrict CSS resources too.
  return `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'none'; style-src 'unsafe-inline'; img-src ${imageSource}; base-uri 'none'; form-action 'none'">
<style>
window { box-sizing: border-box }
body { margin: 0; padding: 0; font: initial; font-size: medium; line-height: normal; color: CanvasText; background: Canvas }
/* Match Windows zh-CN Chrome without inheriting the editor font.
   Keep normal leading and the original 0.67 × 16 × 2.33 heading margins. */
body:where(.vscode-dark, .vscode-light, .vscode-high-contrast, .vscode-high-contrast-light) {
  font-family: "Microsoft YaHei", sans-serif;
  font-size: 16px;
  line-height: normal;
}
:where(body[class*="vscode-"] h6) { font-size: max(0.67em, 12px); margin-block: 2.080733em }
/* Let the browser decide focus visibility and the native focus geometry.
   Component CSS follows these defaults. */
:where(body[class*="vscode-"]) :is(input,button,select,textarea,a):focus {
  outline: revert;
  outline-offset: revert;
  outline-color: light-dark(#101010, #fff);
}
/* Paint a concentric focus ring without rounding its two edges separately.
   Keep the host's native outline in high contrast and forced colors. */
@media (forced-colors: none) {
  :where(body.vscode-light, body.vscode-dark) input:where([type=checkbox], [type=radio]):focus-visible {
    outline-style: none;
  }
  /* Component positioning (absolute, fixed, etc.) takes precedence. */
  :where(body.vscode-light input:is([type=checkbox], [type=radio]):focus-visible,
         body.vscode-dark input:is([type=checkbox], [type=radio]):focus-visible) {
    position: relative;
  }
  :where(body.vscode-light, body.vscode-dark) input:where([type=checkbox], [type=radio]):focus-visible::after {
    content: "";
    position: absolute;
    pointer-events: none;
    inset: -4px;
    border-radius: 4px;
    clip-path: inset(1px round 3px);
    box-shadow: inset 0 0 0 3px light-dark(#101010, #fff);
  }
  ${focusRing ? `/* One scalable stroke keeps the two boundaries concentric at fractional DPI. */
  :where(body.vscode-light, body.vscode-dark) input:where([type=checkbox]):focus-visible::after {
    border-radius: 0;
    clip-path: none;
    box-shadow: none;
    background: url("${focusRing}") center / 100% 100% no-repeat;
  }` : ''}
  :where(body.vscode-light, body.vscode-dark) input:where([type=radio]):focus-visible::after {
    border-radius: 50%;
    clip-path: inset(1px round 50%);
  }
}
/* Keep the native resize hit target. Use a shared diagonal stroke at
   two lengths, aligned to the padding edge independently of editor scrollbars. */
@media (forced-colors: none) {
  :where(body.vscode-light, body.vscode-dark) textarea:dir(ltr)::-webkit-resizer {
    --rv-grip-line: linear-gradient(135deg, transparent calc(50% - .5px),
      light-dark(#666, #aaa) 0 calc(50% + .5px), transparent 0);
    background: var(--rv-grip-line) right 2px bottom 2px / 7px 7px no-repeat,
                var(--rv-grip-line) right 2px bottom 2px / 3px 3px no-repeat;
  }
}
window, scroll { display: block }
scroll { overflow: auto }
a[data-link] { color:#0000ee; text-decoration:underline }
${component.css}
</style></head><body>${body}</body></html>`
}

module.exports = { preview, previewTree }
