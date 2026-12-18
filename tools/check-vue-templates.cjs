// Optional conformance test, never used by the compiler or generated app.
// npm install --prefix target/m21/vue --ignore-scripts vue@3.5.22
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const root = path.resolve(__dirname, '..')
const from = require('node:module').createRequire(
  path.resolve(process.argv[2] || path.join(root, 'target/m21/vue'), 'package.json')
)
const { parse, compileTemplate, version } = from('@vue/compiler-sfc')
const vue = from('vue')
// Run DOM directives in the renderer with a minimal in-memory host.
const renderer = vue.createRenderer({
  createElement: tag => ({tag, style: {}, children: [], addEventListener() {}}),
  createText: text => ({text}),
  createComment: text => ({text}),
  setElementText(el, text) { el.text = text },
  patchProp(el, key, old, value) { el[key] = value },
  insert(child, parent) { parent.children.push(child) },
  remove() {},
})
const fixtures = ['rust-counter/Counter', 'rust-counter/Struct', 'rust-app/src/Counter', 'rust-counter/Interactive']
for (const file of fixtures) {
  const filename = path.join(root, 'examples', file + '.rv')
  const { descriptor, errors } = parse(fs.readFileSync(filename, 'utf8'), { filename })
  assert.deepEqual(errors, [])
  assert.equal(descriptor.script.lang, 'rust')
  const source = descriptor.template.content
  const compilerOptions = { isCustomElement: () => true }
  const result = compileTemplate({ source, filename, id: 'fixture', compilerOptions })
  assert.deepEqual(result.errors, [])
  // Only trusted, fixed test templates are executed. The Rust script is ignored.
  const render = vue.compile(source, compilerOptions)
  const interactive = file.endsWith('Interactive')
  let count = 0
  let focused = false
  for (const expected of [0, 1, 2]) {
    const ctx = { state: file.endsWith('Struct') ? { count } : count, display: String(count),
      doubled: count * 2, count, has_focus: focused, focused() { focused = true },
      increment() { count++ }, reset() { count = 0 } }
    const tree = {children: []}
    const app = renderer.createApp({render: () => render(ctx, [])})
    app.mount(tree)
    const nodes = tree.children[0].children[0].children.filter(v => v.tag)
    const buttons = nodes.filter(n => n.tag === 'button')
    const texts = nodes.filter(n => n.tag === 'text').map(n => n.text)
    assert.equal(count, expected)
    if (interactive) {
      assert.equal(texts[0], ['Ready', 'First', 'More'][count])
      assert.equal(texts[1], count + ' × 2 = ' + count * 2)
      assert.equal(nodes[2].style.display === 'none', count !== 2)
      assert.equal(texts.includes('Focused'), focused)
      if (count) assert.ok(texts.includes('Ratio ' + 10 / count))
      assert.equal(buttons[1].disabled, !count)
      assert.equal(nodes[1].style.color, count ? '#003366' : '#111111')
      buttons[0].onFocus()
    } else {
      assert.deepEqual(texts, ['Count ' + count, 'Double ' + count * 2])
    }
    buttons[0].onClick()
    if (interactive && expected === 2) {
      buttons[1].onClick()
      assert.equal(count, 0)
    }
    app.unmount()
  }
  console.log('Vue', version, file, 'ok')
}

// Cross-check actual component slots, v-model and keyed lists as Vue templates.
const nested = {}
for (const file of [
  'examples/rust-tasks/App', 'examples/rust-tasks/Entry',
  'apps/cli/tests/fixtures/rust/nested/App', 'apps/cli/tests/fixtures/rust/nested/Tally.vue',
  'apps/cli/tests/fixtures/rust/bindings/App', 'apps/cli/tests/fixtures/rust/bindings/Action',
  'apps/cli/tests/fixtures/rust/bindings/Panel',
]) {
  const filename = path.join(root, file.endsWith('.vue') ? file : file + '.rv')
  const { descriptor, errors } = parse(fs.readFileSync(filename, 'utf8'), { filename })
  assert.deepEqual(errors, [])
  assert.equal(descriptor.script.lang, 'rust')
  const compilerOptions = { isCustomElement: tag => ['window', 'text'].includes(tag) }
  const result = compileTemplate({ source: descriptor.template.content, filename, id: 'tasks', compilerOptions })
  assert.deepEqual(result.errors, [])
  if (file.includes('/nested/')) {
    nested[path.parse(filename).name] = vue.compile(descriptor.template.content, compilerOptions)
  }
  console.log('Vue', version, file, 'template ok')
}

// Run the nested templates with equivalent data on Vue. Inspect only rendered
// sibling order and bound action arguments, independent of DOM input behavior.
for (const reversed of [false, true]) {
  const groups = (reversed ? ['B', 'A'] : ['A', 'B']).map(id => ({
    id, open: true, items: (reversed ? [2, 1] : [1, 2]).map(id => ({
      id, title: 'start', done: false, tags: ['tag'],
    })),
  }))
  let picked
  const ctx = {
    groups, suffixes: ['end'], disabled: false, tone: 'highlight quiet', last: '-',
    pick(...args) { picked = args }, count() {}, fold() {}, reverse() {}, clear() {},
  }
  const app = renderer.createApp({render: () => nested.App(ctx, [])})
  app.component('Tally', {
    props: ['label'], emits: ['notify'], data: () => ({count: 0}), methods: {increment() {}},
    render: nested.Tally,
  })
  const tree = {children: []}
  app.mount(tree)
  const nodes = tree.children[0].children[0].children
  const picks = nodes.filter(n => n.tag === 'button' && n.text.startsWith('Pick '))
  assert.deepEqual(picks.map(n => n.text), reversed
    ? ['Pick B2', 'Pick B1', 'Pick A2', 'Pick A1']
    : ['Pick A1', 'Pick A2', 'Pick B1', 'Pick B2'])
  picks.find(n => n.text === 'Pick A1').onClick()
  assert.deepEqual(picked, reversed ? ['A', 1, 1, 1] : ['A', 1, 0, 0])
  app.unmount()
}
console.log('Vue', version, 'nested order and arguments ok')
