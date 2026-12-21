// The bundled reference is generated from the same Rust records as CLI inspection.
const { parseDocument } = require('htmlparser2')
const { probes } = require('../../docs/reference/css-probes.json')
const records = new Map(probes.map(row => [row.property, row]))

function cssProbeAt(source, offset) {
  const blocks = parseDocument(source, {
    recognizeSelfClosing: true, withStartIndices: true, withEndIndices: true,
    decodeEntities: false
  }).children
  const style = blocks.find(n => n.name === 'style' && !('src' in n.attribs) &&
    n.startIndex <= offset && offset <= n.endIndex)
  const body = style?.children.find(n => n.type === 'text' &&
    n.startIndex <= offset && offset <= n.endIndex)
  if (!body) return
  const text = body.data
  const at = offset - body.startIndex
  // Only offer a reference at a declaration boundary, outside strings and comments.
  let boundary = false
  let depth = 0
  let parens = 0
  let quote = ''
  for (let i = 0; i <= at; i++) {
    const c = text[i]
    if (c === '\\') { i++; continue }
    if (quote) {
      if (c === quote) quote = ''
      continue
    }
    if (text.startsWith('/*', i)) {
      i = text.indexOf('*/', i + 2)
      if (i < 0) return
      i++
      continue
    }
    if (c === '"' || c === "'") { quote = c; boundary = false; continue }
    if (c === '(') parens++
    if (c === ')') parens--
    if (parens || /\s/.test(c)) continue
    if (c === '{') { depth++; boundary = true; continue }
    if (c === '}') { depth--; boundary = true; continue }
    if (c === ';') { boundary = true; continue }
    if (depth > 0 && boundary) {
      const name = /^[a-z-]+(?=\s*:)/i.exec(text.slice(i))?.[0]
      if (name && at < i + name.length) return records.get(name.toLowerCase())
    }
    boundary = false
  }
}

function describe(row) {
  const sample = row.property + ': ' + row.value
  const extra = row.renderer ? '\n' + row.renderer.requires + ' → ' + row.renderer.outcome : ''
  return 'Ruvue · <' + row.tag + '> · ' + sample + '\n' +
    'Compile probe (locked renderer) · ' + row.outcome + ' · ' + row.state +
    (row.diagnostic ? ' · ' + row.diagnostic : '') + extra +
    '\nThis sample does not certify layout or painting.'
}

module.exports = { cssProbeAt, describe }
