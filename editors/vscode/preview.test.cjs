const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const { preview } = require('./preview.cjs')

test('renders Rust example with scoped styles and nested template', () => {
  const html = preview(fs.readFileSync('../../examples/rust-tasks/App.rv', 'utf8'))
  assert.match(html, /width:440px;height:440px/)
  assert.match(html, /\{\{ form.label \}\}/)
  assert.match(html, /\.stack \{ display: flex/)
  assert.doesNotMatch(html, /struct Form|v-for|@click|:disabled=/)
})

test('ignores scripts, including broken source, and preserves unsaved CSS', () => {
  const source = '<template><button @click="run">{{ name }}</button></template><style>button{color:red}</style>'
  assert.equal(preview('<script lang="rust">fn broken(</script>' + source), preview(source))
  assert.notEqual(preview(source.replace('red', 'blue')), preview(source))
  assert.equal(preview('<script>0</script>'), null)
})

test('omits executable markup, external resources and navigation', () => {
  const html = preview(`<template><iframe srcdoc="evil"></iframe><script>alert(1)</script>
    <a href="command:evil">Link</a><img src="https://evil" onerror="evil">
    <input autofocus type="file"/><div title="&quot; onclick=&quot;evil"/></template>`)
  assert.match(html, /script-src 'none'/)
  assert.doesNotMatch(html, /<script|<iframe|href=|onerror|onclick="|src=|autofocus|type="file"/)
})

const { previewTree } = require('./preview.cjs')
const path = require('node:path')
const resolve = (file, src) => path.join(path.dirname(file), src)

test('Rust view imports, named and default slots', async () => {
  const app = '../../examples/rust-tasks/App.rv'
  const read = id => fs.readFileSync(id, 'utf8')
  const html = await previewTree(read(app), app, resolve, read)
  assert.match(html, /placeholder="Task title"/)
  assert.match(html, /slot="heading"/)
  assert.match(html, /<slot name=""><\/slot>/)
  assert.doesNotMatch(html, /fn submit|@click|struct Props/)
})

test('recursive imports cache sources, handle cycles and ignore child code', async () => {
  const files = {
    'App.rv': '<script lang="rust">use crate::views::Child as Alias;</script><template><Alias/><Alias/></template>',
    'Child.rv': '<script lang="rust">use crate::views::Leaf;\nuse crate::views::Missing as Gone;</script><template><Leaf/><Gone>fallback</Gone></template>',
    'Leaf.rv': '<script lang="rust">use crate::views::App;</script><template><button onclick="bad()">leaf</button><App/></template><style>button{color:red}</style>'
  }
  const reads = []
  const html = await previewTree(files['App.rv'], 'App.rv', resolve, id => {
    reads.push(id)
    return files[id]
  })
  assert.equal(reads.length, 3)
  assert.equal(html.match(/<button>leaf/g).length, 2)
  assert.equal(html.match(/button\{color:red\}/g).length, 2)
  assert.match(html, /fallback/)
  assert.doesNotMatch(html, /bad|onclick|<script/)
})

test('uses browser typography without overriding component styles', () => {
  const html = preview('<template><text>Ticket</text></template><style>text { line-height: 23px }</style>')
  assert.match(html, /font: initial; font-size: medium; line-height: normal;/)
  assert.match(html, /font-family: "Microsoft YaHei", sans-serif;\s+font-size: 16px;\s+line-height: normal;/)
  assert.match(html, /:where\(body.*h6\) \{ font-size: max\(0.67em, 12px\)/)
  assert.match(html, /text \{ line-height: 23px \}/)
})

test('preserves heading levels, inert links and only safe vector paths', () => {
  const html = preview(`<template><h6>Heading</h6><a href="command:run">Link</a>
    <svg viewBox="0 0 10 10" onload="bad()"><path fill="currentColor" d="M0 0H5V5Z"/></svg>
    <svg viewBox="0 0 10 10"><foreignObject>bad()</foreignObject></svg></template>`)
  assert.match(html, /<h6>Heading<\/h6>/)
  assert.match(html, /<a data-link>Link<\/a>/)
  assert.match(html, /<path fill="currentColor" d="M0 0H5V5Z"/)
  assert.doesNotMatch(html, /bad\(|command:run|foreignObject|onload|font:inherit/)
})

test('only the body sets border-box unless component CSS opts in', async () => {
  const root = '<script lang="rust">use crate::views::Card;</script><template><Card/></template>'
  const html = await previewTree(root, 'App.rv', resolve,
    () => '<template><div><textarea/><input/><button>OK</button></div></template>')
  assert.doesNotMatch(html, /\*\s*\{\s*box-sizing|overflow:\s*hidden|font:\s*inherit/)
  assert.match(html, /body\s*\{\s*box-sizing:\s*border-box/)
  assert.match(html, /<textarea><\/textarea><input><button>OK<\/button>/)
})

test('local checkbox preview uses a scalable keyboard ring without enabling scripts', async () => {
  const source = '<template><input type="checkbox"/></template>'
  const asset = 'https://example.invalid/assets/focus-ring.svg'
  const html = await previewTree(source, 'App.rv', resolve, () => '', undefined, 'https://example.invalid', asset)
  assert.ok(html.includes('background: url("' + asset + '") center / 100% 100% no-repeat'))
  assert.match(html, /@media \(forced-colors: none\)/)
  assert.match(html, /script-src 'none'/)
  assert.doesNotMatch(preview(source), /focus-ring\.svg/)
  const svg = fs.readFileSync('assets/focus-ring.svg', 'utf8')
  assert.match(svg, /<rect /)
  assert.doesNotMatch(svg, /<script|href=/)
})

test('local style sources retain block order, child scope and static theme attributes', async () => {
  const app = '<script lang="rust">use crate::views::Box;</script>' +
    '<template><div data-theme="light" :data-value="state"><Box/></div></template>' +
    '<style>.a{color:red}</style><style src="./shared.css"></style><style>.a{color:blue}</style>'
  const files = {
    'Box.rv': '<template><div class="a"/></template><style src="./shared.css"></style>',
    'shared.css': '@media (width <= 800px){.a{color:green}}'
  }
  const reads = []
  const render = () => previewTree(app, 'App.rv', resolve, id => {
    reads.push(id)
    return files[id.split(path.sep).join('/')]
  })
  const html = await render()
  assert.match(html, /data-theme="light"/)
  assert.doesNotMatch(html, /data-value|Cannot load/)
  assert.equal(reads.filter(id => id === 'shared.css').length, 1)
  assert.equal(html.split(files['shared.css']).length, 3)
  assert.ok(html.indexOf('color:red') < html.indexOf('color:green'))
  assert.ok(html.indexOf('color:green') < html.indexOf('color:blue'))
  files['shared.css'] = '.a{color:purple}'
  assert.match(await render(), /color:purple/)
})

test('rejects remote and non-CSS paths, reports missing files and isolates raw style text', async () => {
  const source = '<template><button>OK</button></template>' +
    ['https://example.invalid/x.css', '//example.invalid/x.css', 'note.txt', 'missing.css', 'local.css']
      .map(src => '<style src="' + src + '"></style>').join('')
  const reads = []
  const html = await previewTree(source, 'App.rv', resolve, id => {
    reads.push(id)
    if (id === 'local.css') return '/* </StYlE><script>bad()</script> */'
  })
  assert.deepEqual(reads, ['missing.css', 'local.css'])
  assert.match(html, /Cannot load preview CSS: .*missing.css/)
  assert.doesNotMatch(html, /<\/style><script/i)
  assert.match(html, /script-src 'none'/)
})

test('CSS reference is scoped to a declaration and preserves renderer conditions', () => {
  const { cssProbeAt, describe } = require('./css-contract.cjs')
  const sample = '<template><div style="width:0"/></template><style>.x{ /* color:red */ WIDTH:1px; content:";color:red";pointer-events:none;overscroll-behavior-x:contain}</style>'
  const at = key => cssProbeAt(sample, sample.indexOf(key) + 1)
  assert.equal(at('width'), undefined)
  assert.equal(at('color'), undefined)
  assert.equal(at('WIDTH').property, 'width')
  assert.equal(cssProbeAt(sample, sample.lastIndexOf('color')), undefined)
  assert.equal(at('pointer-events').outcome, 'accepted')
  assert.equal(at('pointer-events').renderer, undefined)
  assert.match(describe(at('pointer-events')), /accepted · partial/)
  assert.equal(require('../../docs/reference/capabilities.json').cssLite.pointerEvents.requires, 'pointer-events=1')
  assert.equal(at('overscroll-behavior-x').outcome, 'accepted')
  assert.match(describe(at('overscroll-behavior-x')), /accepted · partial/)
  const css = require('../../docs/reference/capabilities.json').cssLite
  assert.equal(css.interaction.overscrollBehavior.independentAxesRequires, 'scroll-chain-axes=1')
  assert.equal(css.visibility.requires, 'visibility=1')
  assert.match(describe({ ...at('overscroll-behavior-x'), renderer: { requires: 'axis=1', outcome: 'accepted' } }), /axis=1 → accepted/)
  assert.equal(cssProbeAt('<style src="x.css">a{width:0}</style>', 23), undefined)
})

test('fragment launch attributes apply to body without an extra box', async () => {
  const html = await previewTree('<template class="sheet" width="320px" style="color:red"><main>A</main><div>B</div></template>', 'App.rv', resolve, () => '')
  assert.match(html, /<body class="sheet" style="width:320px;color:red"><main>A<\/main><div>B<\/div>/)
})
