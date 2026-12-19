const fs = require('node:fs')
const path = require('node:path')
const assert = require('node:assert/strict')
const tm = require('vscode-textmate')
const onig = require('vscode-oniguruma')

async function test() {
  const extensions = process.argv[2]
  const files = new Map()
  for (const folder of fs.readdirSync(extensions)) {
    const base = path.join(extensions, folder)
    const manifest = path.join(base, 'package.json')
    if (!fs.existsSync(manifest)) continue
    for (const grammar of require(manifest).contributes?.grammars ?? []) {
      files.set(grammar.scopeName, path.join(base, grammar.path))
    }
  }
  const rv = require('./package.json').contributes.grammars[0]
  files.set(rv.scopeName, path.resolve(__dirname, rv.path))
  await onig.loadWASM(fs.readFileSync(require.resolve('vscode-oniguruma/release/onig.wasm')))
  const registry = new tm.Registry({
    onigLib: Promise.resolve(onig),
    async loadGrammar(scope) {
      const file = files.get(scope)
      return file ? tm.parseRawGrammar(fs.readFileSync(file, 'utf8'), file) : null
    }
  })
  const grammar = await registry.loadGrammar(rv.scopeName)
  function tokenize(source) {
    let stack = tm.INITIAL
    return source.split(/\r?\n/).flatMap(line => {
      const result = grammar.tokenizeLine(line, stack)
      stack = result.ruleStack
      return result.tokens.map(t => [line.slice(t.startIndex, t.endIndex), t.scopes])
    })
  }
  function check(tokens, word, scope) {
    assert(tokens.some(([text, scopes]) => text === word && scopes.some(s => s.startsWith(scope))), word + ' missing ' + scope)
  }
  const rust = tokenize(fs.readFileSync('../../examples/rust-tasks/App.rv', 'utf8'))
  for (const directive of ['v-for', ':disabled', '@click', '#heading']) {
    check(rust, directive, 'keyword.control.directive')
  }
  check(rust, 'task', 'meta.embedded.inline')
  check(rust, 'struct', 'storage.type')
  check(rust, 'display', 'support.type.property-name')
  const ts = tokenize(fs.readFileSync('../../tools/performance/App.rv', 'utf8'))
  check(ts, 'const', 'storage.type.ts')
  check(ts, 'template', 'entity.name.tag')
  const js = tokenize('<!-- <script> -->\n<script setup>const n = 42</script>\n<template>{{ n }}</template>')
  check(js, '42', 'constant.numeric')
  check(js, 'n', 'meta.embedded.inline')
  console.log('Ruvue grammar tests passed')
}
test().catch(error => { console.error(error); process.exitCode = 1 })
