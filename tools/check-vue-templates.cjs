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
  createElement: tag => ({tag, style: {}, children: []}),
  createComment: text => ({text}),
  setElementText(el, text) { el.text = text },
  patchProp(el, key, old, value) { el[key] = value },
  insert(child, parent) { parent.children.push(child) },
  remove() {},
})
const fixtures = ['rust-counter/Counter', 'rust-counter/Struct', 'rust-app/src/Counter', 'rust-counter/Interactive']
for (const file of fixtures) {
  const filename = path.join(root, 'examples', file + '.ruvue')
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
