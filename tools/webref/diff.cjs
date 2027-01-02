'use strict';
// Built-ins only. The CI scope job already has the full Git history.
const fs = require('node:fs');
const {execFileSync} = require('node:child_process');
const root = require('node:path').resolve(__dirname,'../..');
const projection = 'apps/cli/src/webref.json';
const audit = 'docs/architecture/webref-audit.json';
const git = (...args) => execFileSync('git',args,{cwd:root,encoding:'utf8',maxBuffer:8*1024*1024}).trim();

function compare(after, report, base) {
  let commit = null;
  if (base) {
    try {
      commit = git('rev-parse','--verify','--quiet','--end-of-options',base+'^{commit}');
    } catch (error) {
      if (process.env.GITHUB_EVENT_NAME !== 'push' || error.status !== 1) throw error;
    }
  }
  const label = commit ? commit.slice(0,12) : 'empty baseline (new ref or unreachable push base, all entries listed)';
  const previous = path => commit && git('ls-tree',commit,'--',path) ?
    JSON.parse(git('show',commit+':'+path)) : {};
  const before = previous(projection);
  const baseline = previous(audit);
  const changes = {};
  for (const [section,a,b] of [
    ['web',before.web,after.web],['events',before.events,after.events],
    ['packages',baseline.sources,report.sources],['coverage',baseline.groups,report.groups],
  ]) {
    changes[section] = [...new Set([...Object.keys(a??{}),...Object.keys(b??{})])].sort()
      .filter(k=>JSON.stringify(a?.[k])!==JSON.stringify(b?.[k]));
  }
  const summary = {base:commit,previous:before.indexHash??null,current:after.indexHash,changes};
  console.log(JSON.stringify(summary,null,2));
  if (process.env.GITHUB_STEP_SUMMARY) {
    const counts = Object.entries(changes).map(([k,v])=>k+' '+v.length).join(', ');
    fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY,
      'WebRef comparison with '+label+' ('+counts+'). Index changed: '+
      (before.indexHash!==after.indexHash)+'. See the scope log for member names.\n');
  }
}
module.exports = {compare};
if (require.main===module) {
  process.chdir(root);
  const base = process.env.WEBREF_BASE;
  if (base && !/^[a-f0-9]{40}$/.test(base)) throw Error('Invalid integration base');
  const read = path => JSON.parse(fs.readFileSync(path));
  if (['pull_request','merge_group'].includes(process.env.GITHUB_EVENT_NAME) &&
      (!base || /^0+$/.test(base))) throw Error('Missing integration base');
  const parent = git('rev-list','--parents','-n','1','HEAD').split(' ')[1];
  compare(read(projection),read(audit),base ? (/^0+$/.test(base) ? null : base) : parent);
}
