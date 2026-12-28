'use strict';

// Compare names, independently of routing and platform behavior tests.
const { readFileSync } = require('node:fs');
const path = require('node:path');

const checkPolicy = process.argv[4] === '--check-policy';
if (process.argv.length !== (checkPolicy ? 5 : 4)) {
  throw new Error('Expected the TypeScript package directory and a capabilities JSON file [--check-policy]');
}

const tsRoot = path.resolve(process.argv[2]);
const ts = require(tsRoot);
const caps = JSON.parse(readFileSync(process.argv[3], 'utf8').replace(/^\uFEFF/, '')).eventContract;
const file = path.join(tsRoot, 'lib', 'lib.dom.d.ts');
const program = ts.createProgram([file], { noEmit: true, skipLibCheck: true, lib: ['lib.es2022.d.ts'] });
const checker = program.getTypeChecker();
const doc = program.getSourceFile(file);
if (!doc || program.getSyntacticDiagnostics(doc).length) throw new Error('Missing or invalid lib.dom.d.ts');

const actual = new Set(caps.events.map(event => event.name));
if (!actual.size || actual.size !== caps.events.length) throw new Error('Missing or duplicate event');
const result = {
  typescript: ts.version,
  registered: actual.size,
  events: [...actual],
  routerOnly: caps.events.filter(event => event.candidateBinding === 'router-only').map(event => event.name),
  maps: {},
};
for (const name of ['GlobalEventHandlersEventMap', 'HTMLElementEventMap', 'DocumentEventMap', 'WindowEventMap']) {
  const def = doc.statements.find(node => ts.isInterfaceDeclaration(node) && node.name.text === name);
  if (!def) throw new Error('Missing ' + name);
  const names = checker.getPropertiesOfType(checker.getTypeAtLocation(def)).map(sym => sym.name).sort();
  if (!names.length) throw new Error('Empty ' + name);
  const shared = names.filter(n => actual.has(n));
  result.maps[name] = {
    total: names.length,
    shared: shared.length,
    percent: Number((shared.length * 100 / names.length).toFixed(2)),
    absent: names.filter(n => !actual.has(n)),
    extra: [...actual].filter(n => !names.includes(n)),
  };
}
if (checkPolicy) {
  // Keep every missing name in the raw map. A decision only affects triage.
  const policy = JSON.parse(readFileSync(path.join(__dirname, 'html-event-policy.json'), 'utf8'));
  const absent = new Set(result.maps.HTMLElementEventMap.absent);
  const known = new Set();
  const review = { reference: policy.reference, deferred: [], excluded: [], resolved: [], removedFromMap: [] };
  for (const status of ['deferred', 'excluded']) {
    for (const names of Object.values(policy[status])) {
      for (const name of names) {
        if (known.has(name)) throw new Error('Duplicate event decision: ' + name);
        known.add(name);
        if (absent.has(name)) review[status].push(name);
        else if (result.maps.HTMLElementEventMap.extra.includes(name) || !actual.has(name)) review.removedFromMap.push(name);
        else review.resolved.push(name);
      }
    }
  }
  review.unclassified = [...absent].filter(name => !known.has(name));
  result.htmlPolicy = review;
  if (review.unclassified.length) process.exitCode = 1;
}
console.log(JSON.stringify(result, null, 2));
