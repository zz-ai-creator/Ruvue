// Exercise the actual binding with controlled host failures and no renderer.
const assert = require("node:assert/strict")
const fs = require("node:fs")
const vm = require("node:vm")
const source = fs.readFileSync(require.resolve("../crates/ruvue-backend-ruvis/src/emit/timers.js"),"utf8")
for (const WeakRef of [globalThis.WeakRef, undefined]) {
  const active = new Set()
  let next = 0, fail = false, disposed
  function invoke(name, token, raw) {
    if (name === "subscription") return ++next
    if (name === "subscribed") return active.has(Number(token))
    if (name === "unsubscribe") return active.delete(Number(token))
    assert.equal(name, "web")
    const op = JSON.parse(raw)
    if (op.byId) return [op.byId]
    if (op.disconnected) return op.disconnected.filter(id => id !== "1")
    if (op.subscribe) {
      if (fail) return null
      active.add(op.subscribe[3])
      return true
    }
    throw Error("Unexpected host operation " + raw)
  }
  const clock = vm.runInNewContext(source + "\n__newTimers()", {
    WeakRef, __rvHost: (...args) => JSON.stringify(invoke(...args))
  })
  const scope = clock.scope(fn => {disposed = fn})
  const find = id => scope.document.getElementById(String(id))
  const a = find(1), fn = () => {}
  for (let i = 2; i < 2000; i++) find(i)
  assert.equal(a, find(1))
  assert.equal(a.focus, find(2).focus)
  Object.freeze(a)
  assert.equal(a.native, a.native)
  for (const key of ["element","elements","mountedDocument","revision"]) assert(!(key in scope))
  for (const key of ["request","act","syntheticEvents","queueFocus"]) assert(!(key in a))
  assert(a.addEventListener("click", fn))
  assert(find(1).addEventListener("click", fn))
  assert.equal(active.size, 1)
  fail = true
  assert(find(1).removeEventListener("click", fn))
  assert.equal(active.size, 0)
  assert.equal(a.addEventListener("click", fn), false)
  fail = false
  assert(a.addEventListener("click", fn))
  assert(a.removeEventListener("click",fn))
  assert(a.addEventListener("click",fn,{once:true}))
  active.clear() // UI consumed once before the next worker tick
  assert(a.addEventListener("click",fn,{once:true}))
  assert.equal(active.size,1)
  disposed()
  assert.equal(active.size, 0)
  assert.equal(clock.entries().length, 0)
}
console.log("Identity, shared methods, retirement, failure and disposal passed")
