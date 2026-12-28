/** Offline projection test. Run node tools/events/path_cache.mjs from the workspace. */
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {runInNewContext} from "node:vm";

const core = ["event", "listener"].map(file =>
    readFileSync("crates/ruvue-compiler/src/"+file+".js","utf8")).join("\n");
let identity = 0, parses = 0;
const invoke = runInNewContext(core + `
    const makeScope = () => ({
        reference: key => ({key}), document: {}, defaultView: {},
        paths: new WeakMap(), reachesWindow: name => name !== "load"
    });
    __rvEventScopes.root = makeScope();
    ((fn, path, owner) => {
        if (owner && !__rvEventScopes.has(owner)) __rvEventScopes.set(owner, makeScope());
        return __rvInvokeListener(fn,0,{type:"click",eventPhase:1},
            "target","ancestor",path,"PointerEvent",owner);
    })
`, {
    __rvEventControl(key) {assert.equal(key,"identity");return identity},
    JSON: {parse(text){parses++;return JSON.parse(text)}}
});
for (const connected of [true,false]) {
    identity++;
    const keys = Array.from({length:101}, (_,i) => String(i+1));
    const ids = keys.map(() => 'x,"]漢字');
    let event;
    const initial = parses;
    for (const owner of [null,{}]) {
        for (const index of [100,99,10,9,1]) {
            invoke(e => {
                event ??= e;
                assert.equal(e,event);
                const path=e.composedPath();
                assert.equal(path.length,keys.length+(connected?2:0));
                assert.equal(e.currentTarget,path[index]);
                assert.equal(e.currentTarget.key,keys[index]);
                assert.equal(e.target,path[0]);
                path.length=0;
            }, JSON.stringify([index,ids,keys,connected]),owner);
            assert.equal(event.currentTarget,null);
            assert.equal(event.composedPath().length,0);
        }
    }
    console.log({connected, fullParses:parses-initial});
    assert.equal(parses-initial,2);
}
