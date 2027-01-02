'use strict';
const fs = require('node:fs');
const assert = require('node:assert/strict');
const {createHash} = require('node:crypto');
const {execFileSync} = require('node:child_process');
process.chdir(__dirname);
const read = path => JSON.parse(fs.readFileSync(path));
const hash = data => createHash('sha256').update(JSON.stringify(data)).digest('hex');
const sorted = xs => [...new Set(xs)].sort();
function group(rows, key) {
  return Object.groupBy(rows, row => row[key]);
}

async function index() {
  const lock = read('package-lock.json').packages;
  const manifest = read('package.json').dependencies;
  assert.deepEqual(manifest,lock[''].dependencies);
  for (const [name,version] of Object.entries(manifest))
    assert.equal(version,lock['node_modules/'+name].version,'pin exact versions: '+name);
  const sources = {};
  for (const [path, pkg] of Object.entries(lock)) {
    if (!path) continue;
    assert.equal(read(path + '/package.json').version, pkg.version);
    assert.match(pkg.integrity, /^sha512-/);
    sources[path.slice('node_modules/'.length)] = [pkg.version, pkg.integrity];
  }
  const ast = await require('@webref/idl').parseAll();
  const definitions = Object.keys(ast).sort().flatMap(spec =>
    ast[spec].map(node => ({spec, ...node.toJSON()})));
  const idl = group(definitions.filter(d => d.name), 'name');
  const includes = group(definitions.filter(d => d.type === 'includes'), 'target');
  const elements = await require('@webref/elements').listAll();
  const tags = group(Object.keys(elements).sort().flatMap(spec =>
    elements[spec].elements.map(e => ({spec, ...e}))), 'name');
  const events = group(await require('@webref/events').listAll(), 'type');
  const css = await require('@webref/css').listAll();
  const unresolved = new Set();
  function ref(kind, name) {
    if (name && !idl[name]) unresolved.add(kind + '/' + name);
  }
  for (const d of definitions) {
    ref('base', d.inheritance);
    if (d.type === 'includes') {
      ref('target', d.target);
      ref('mixin', d.includes);
    }
  }
  for (const e of Object.values(tags).flat()) ref('tag', e.interface);
  for (const e of Object.values(events).flat()) {
    ref('event', e.interface);
    for (const t of e.targets ?? []) ref('eventTarget', t.target);
  }
  return {sources, idl, includes, tags, events, css, unresolved: sorted(unresolved)};
}

function lookup(db, name) {
  if (!/^[\w-]+(?:\.[\w-]+)?$/.test(name)) return [];
  const [owner, member] = name.split('.');
  const seen = new Set();
  const hits = [];
  function visit(type) {
    if (!type || seen.has(type)) return;
    seen.add(type);
    for (const d of db.idl[type] ?? []) {
      if (!member && !d.partial && d.type === 'interface') hits.push([type,d.spec,d.type]);
      if (!member) continue;
      for (const m of d.members ?? []) {
        if (m.name === member) hits.push([type,d.spec,m.type]);
        // Web IDL generates these operations for setlike declarations.
        if (m.type === 'setlike' && (member === 'has' ||
            (!m.readonly && ['add','delete'].includes(member)))) hits.push([type,d.spec,'setlike']);
      }
      visit(d.inheritance);
    }
    if (member) for (const link of db.includes[type] ?? []) visit(link.includes);
  }
  visit(owner);
  return hits;
}

// Follow inheritance and mixins without treating an IDL name as a template spelling.
function reflections(db, owner) {
  const map = new Map();
  const seen = new Set();
  function visit(type) {
    if (!type || seen.has(type)) return;
    seen.add(type);
    for (const d of db.idl[type] ?? []) {
      for (const m of d.members ?? []) {
        if (m.type !== 'attribute') continue;
        const reflect = m.extAttrs.find(a=>a.name==='Reflect');
        if (!reflect) continue;
        const content = reflect.rhs ? JSON.parse(reflect.rhs.value) : m.name.toLowerCase();
        if (!map.has(content)) map.set(content, new Set());
        map.get(content).add(m.name);
      }
      visit(d.inheritance);
    }
    for (const link of db.includes[type] ?? []) visit(link.includes);
  }
  visit(owner);
  return map;
}

function attributeRelations(db,cap,attributes) {
  const links = {};
  const counts = {};
  const tables = new Map();
  for (const [name,tags] of Object.entries(attributes)) {
    const groups = new Map();
    for (const tag of tags) {
      const contract = cap.elementContracts[tag];
      const spec = tag === 'svg' ? 'SVG2' : 'html';
      const owner = contract.semantics === 'native' ? undefined :
        db.tags[tag]?.find(t=>t.spec===spec)?.interface;
      const content = contract.attributeAliases?.[name] ?? name;
      const state = contract.attributeState?.[content];
      let relation = {kind:'unresolved'};
      if (!owner) relation = {kind:'native'};
      else if (name==='data-*') relation = {kind:'dataset-family'};
      else {
        if (!tables.has(owner)) tables.set(owner,reflections(db,owner));
        const reflected = sorted(tables.get(owner).get(content) ?? []);
        if (state) {
          assert(lookup(db,owner+'.'+state.current).some(h=>h[2]==='attribute'),tag+'.'+name);
          if (state.content) assert.deepEqual(reflected,[state.content],tag+'.'+name);
          else assert.equal(reflected.length,0,tag+'.'+name);
          relation = {kind:state.content?'default-and-current':'current-only',...state};
        } else if (reflected.length) {
          relation = {kind:'idl-reflect',members:reflected};
        } else {
          // Some standard relations are defined by prose without a [Reflect] annotation.
          const member = ({class:'className',tabindex:'tabIndex',datetime:'dateTime',
            popovertarget:'popoverTargetElement',popovertargetaction:'popoverTargetAction'})[content] ?? content;
          if (lookup(db,owner+'.'+member).some(h=>h[2]==='attribute'))
            relation = {kind:'idl-attribute-only',member};
        }
      }
      if (content!==name) relation.aliasOf = content;
      const key = JSON.stringify(relation);
      if (!groups.has(key)) groups.set(key,{...relation,tags:[]});
      groups.get(key).tags.push(tag);
      counts[relation.kind] = (counts[relation.kind] ?? 0)+1;
    }
    links[name] = [...groups.values()];
  }
  return {counts,links};
}

// Only link receivers in the local UI vocabulary. Preserve each target's own flags.
// Missing WebRef flags remain unknown. Local dispatch always comes from the Rust contract.
function project(db, report) {
  const cap = read('../../docs/reference/capabilities.json');
  const receivers = new Set(['Element','HTMLElement','SVGElement','Document','Window','Node','Text']);
  for (const [tag,contract] of Object.entries(cap.elementContracts)) {
    if (contract.semantics === 'native') continue;
    for (const t of db.tags[tag] ?? []) {
      if (t.spec === (tag==='svg'?'SVG2':'html') && t.interface) receivers.add(t.interface);
    }
  }
  const events = {};
  function compareFlag(local, upstream) {
    if (typeof upstream !== 'boolean') return 'unknown';
    if (local === 'Conditional') return 'conditional';
    assert(['Yes','No'].includes(local));
    return (local === 'Yes') === upstream ? 'equal' : 'different';
  }
  for (const {name,corePayloads,bubbles,cancelable} of cap.eventContract.events) {
    const evidence = [];
    for (const e of db.events[name] ?? []) {
      const targets = (e.targets ?? []).filter(t=>receivers.has(t.target))
        .map(t=>({target:t.target,bubbles:t.bubbles ?? null,
          bubbleComparison:compareFlag(bubbles,t.bubbles)}));
      if (targets.length) evidence.push({interface:e.interface,targets,
        localPayload:corePayloads.includes(e.interface),
        cancelable:e.cancelable ?? null,cancelComparison:compareFlag(cancelable,e.cancelable),
        href:e.href ?? e.src?.href ?? null});
    }
    const unmatched = corePayloads.filter(i=>!evidence.some(e=>e.interface===i));
    const status = !db.events[name] ? 'unlisted' : !evidence.length ? 'no-ui-target' :
      unmatched.length ? 'payload-gap' : 'payload-listed';
    events[name] = {status,unmatched,evidence,behaviorVerified:false};
  }
  const web = {};
  for (const qualified of cap.liteContract.allowedMembers) {
    if (!qualified.startsWith('web.')) continue;
    const key = qualified.slice(4);
    const direct = report.members[key];
    // Reviewed Element projections only. Never promote unrelated owner candidates.
    const owners = key==='Element.setSelectionRange' ? report.ownerCandidates[key] ?? [] :
      key==='Element.style' ? ['HTMLElement'] : [];
    const member = key.split('.')[1];
    const hits = direct.length ? direct : owners.flatMap(o=>lookup(db,o+'.'+member));
    const declarations = [];
    for (const [owner,spec,kind] of hits) {
      const defs = db.idl[owner].filter(d=>d.spec===spec);
      const signatures = defs.flatMap(d=>d.members ?? []).filter(m=>
        kind==='interface' ? m.type==='constructor' : m.type===kind && (kind==='setlike'||m.name===member));
      if (!declarations.some(d=>d.owner===owner && d.spec===spec && d.kind===kind))
        declarations.push({owner,spec,kind,signatureHash:hash(signatures),
          idl:signatures.map(m=>require('webidl2').write([m]).trim().replace(/\s+/g,' '))});
    }
    web[key] = {signatureVerified:false,status:direct.length?'direct':owners.length?'receiver-specific':'unlisted',declarations};
  }
  return {grantsAccess:false,indexHash:report.indexHash,web,events};
}

function audit(db) {
  const cap = read('../../docs/reference/capabilities.json');
  const matrix = read('../../docs/architecture/style-matrix.json');
  const current = JSON.parse(execFileSync('python', ['-B','-c',
    'import sys,json;sys.path.insert(0,"..");import style_matrix_audit as m;print(json.dumps(m.build()))']));
  assert.deepEqual(matrix,current,'refresh style-matrix.json');
  const properties = group(db.css.properties,'name');
  assert.deepEqual(cap.liteContract,read('../../apps/cli/src/lite-policy.json'));
  const registry = cap.propertyRegistry.properties;
  for (const [name,row] of Object.entries(registry)) {
    if (row.declarationKey) assert(registry[row.declarationKey],name);
    if (row.inlineSlot) assert.equal(registry[row.inlineSlot]?.inlineSlot,row.inlineSlot,name);
  }
  const groups = {};
  function compare(kind, items, resolve) {
    const entries = sorted(items);
    const missing = entries.filter(x => !resolve(x)?.length);
    groups[kind] = {total:entries.length, matched:entries.length-missing.length, missing};
  }
  const rows = kind => matrix.rows.filter(x => x.kind === kind);
  const names = kind => rows(kind).map(x => x.name);
  const allowed = cap.liteContract.allowedMembers;
  const web = allowed.filter(x=>x.startsWith('web.')).map(x=>x.slice(4));
  const html = tag => db.tags[tag]?.filter(t => t.spec === 'html');
  compare('html',cap.elements,html);
  compare('svgCandidates',groups.html.missing,x=>db.tags[x]?.filter(t=>t.spec==='SVG2'));
  compare('css',names('css'),x=>properties[x]);
  const cssEvidence = {};
  for (const key of ['static','reactive','animation','web','hmr']) {
    cssEvidence[key] = Object.fromEntries(Object.entries(group(rows('css'),key))
      .map(([status, props]) => [status,props.length]));
  }
  const members = {};
  for (const [kind, items] of Object.entries({web,DOM:names('DOM'),CSSOM:names('CSSOM'),TypedOM:names('TypedOM')}))
  {
    compare(kind,items,x => members[x] = lookup(db,x));
    groups[kind].source = kind === 'web' ? 'liteContract.allowedMembers' : 'style-matrix candidates';
    groups[kind].listed = items.filter(x=>web.includes(x)).length;
  }
  const ownerCandidates = {};
  for (const missing of groups.web.missing) {
    const member = missing.split('.')[1];
    ownerCandidates[missing] = Object.keys(db.idl).filter(k =>
      member && db.idl[k].some(d => d.members?.some(m=>m.name===member)));
  }
  const events = cap.eventContract.events;
  compare('event',events.map(e=>e.name),x=>db.events[x]);
  const allTargetInterfaceDifferences = [];
  for (const {name,interface: local} of events) {
    const upstream = sorted((db.events[name] ?? []).map(e=>e.interface).filter(Boolean));
    if (upstream.join('|') !== sorted(local.split('|')).join('|'))
      allTargetInterfaceDifferences.push({
        name, localOnly:local.split('|').filter(i=>!upstream.includes(i)),
        upstreamOnly:upstream.filter(i=>!local.split('|').includes(i)),
        definitions:(db.events[name] ?? []).map(e=>({interface:e.interface,targets:e.targets,href:e.href}))
      });
  }
  const attributes = {};
  const directives = {};
  const bindings = [];
  for (const {name,tag} of rows('element')) {
    if (name.startsWith('@')) bindings.push(name.slice(1).split('.')[0]);
    else if (name.startsWith("v-")) (directives[name] ??= []).push(tag);
    else (attributes[name] ??= []).push(tag);
  }
  compare('boundEvent',bindings,x=>db.events[x]);
  return {scope:'name-only',grantsAccess:false, sources:db.sources,indexHash:hash(db),
    matrixHash:hash(matrix),capabilitiesHash:hash(cap),unresolved:db.unresolved,
    referenceKinds:['inheritance','includes.target','includes.mixin','element.interface','event.interface','event.target'],
    inventory:{idlNames:Object.keys(db.idl).length,cssProperties:Object.keys(properties).length,
      tagNames:Object.keys(db.tags).length,eventNames:Object.keys(db.events).length},
    groups,cssEvidence,members,ownerCandidates,allTargetInterfaceDifferences,attributeRelations:attributeRelations(db,cap,attributes),bindingRows:bindings.length,
    outsideWebRef:{directives,vue:names('vue'),otherMembers:allowed.filter(x=>!x.startsWith('web.'))}};
}

index().then(db=>{
  assert.deepEqual(db.unresolved, [], 'unresolved cross-package references');
  assert.equal(lookup(db,'URL.href.fake').length,0);
  assert(lookup(db,'Document.fonts').some(([type])=>type==='FontFaceSource'));
  assert(lookup(db,'HTMLElement.classList').length);
  assert(lookup(db,'Element.scrollTo').length >= 2);
  const report = JSON.parse(JSON.stringify(audit(db)));
  for (const relation of Object.values(report.attributeRelations.links).flat()) {
    if (relation.tags.includes('canvas')) assert.equal(relation.kind,'native');
  }
  assert.equal(report.groups.boundEvent.missing.includes('submit.prevent'),false);
  const file = '../../docs/architecture/webref-audit.json';
  const projection = '../../apps/cli/src/webref.json';
  const projected = project(db,report);
  for (const [key,item] of Object.entries(projected.web))
    assert(item.declarations.length, 'Missing reviewed Web IDL declaration for '+key);
  assert.deepEqual(projected.web['Element.setSelectionRange'].declarations.map(d=>d.owner).sort(),
    ['HTMLInputElement','HTMLTextAreaElement']);
  assert(projected.web['Element.scrollTo'].declarations.some(d=>d.idl.length>=2));
  assert(projected.events.selectionchange.evidence.some(e=>e.targets.some(t=>t.bubbleComparison==='conditional')));
  assert(!JSON.stringify(projected.events.reset).includes('XRReferenceSpace'));
  assert(projected.events.reset.evidence.some(e=>e.targets.some(t=>t.target==='HTMLFormElement')));
  if (process.argv.includes('--diff')) {
    const {compare} = require('./diff.cjs');
    compare(projected,report,process.argv[process.argv.indexOf('--diff')+1] ?? 'HEAD');
    return;
  }
  for (const [path,data] of [[file,report],[projection,projected]]) {
    if (process.argv.includes('--check')) {
      if (hash(read(path))!==hash(data)) throw new Error('Stale '+path+'; review npm run diff before regeneration');
    } else fs.writeFileSync(path,JSON.stringify(data,null,2)+'\n');
  }
  fs.writeFileSync('index.json',JSON.stringify(db)+'\n');
  console.log(report.inventory,report.groups,report.ownerCandidates,report.unresolved);
}).catch(error=>{ console.error(error);process.exitCode=1; });
