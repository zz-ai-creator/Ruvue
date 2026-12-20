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
    if(op==="children")return active.size?["2"]:[]
    if(op==="classes")return ["editor"]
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
  const children=a.children
  assert.equal(children.length,0)
  assert.equal(a.classList,a.classList)
  assert(a.classList.contains("editor"))
  assert.equal(a.classList.item(2),null)
  for (const key of ["element","elements","mountedDocument","revision"]) assert(!(key in scope))
  for (const key of ["request","act","syntheticEvents","queueFocus"]) assert(!(key in a))
  assert(a.addEventListener("click", fn))
  assert(find(1).addEventListener("click", fn))
  const internal=clock.entries()[0][0]
  scope.clearTimeout(internal)
  scope.clearInterval(internal)
  scope.cancel(internal)
  assert.equal(clock.entries().length,1)
  const publicId=scope.setTimeout(fn,10)
  scope.clearInterval(publicId)
  assert.equal(clock.entries().length,1)
  assert.equal(active.size, 1)
  assert.equal(children[0],find(2))
  assert.equal(a.children,children)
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
async function lifecycle(){
  let dispose, command, result
  const frames=new Set(), releases=[]
  function host(name, token, raw){
    if(name==="readText"||name==="writeText"){
      if(command)return null
      command=[name,token]
      return "7"
    }
    if(name==="textResult"){
      if(!result)return null
      assert.equal(token,"7")
      command=null
      const reply=result
      result=null
      return reply
    }
    if(name==="cancelText"){command=null;return null}
    if(name==="subscription")return 23
    assert.equal(name,"web")
    const op=JSON.parse(raw)
    if(op.byId)return ["1"]
    if(op==="requestFrame"){frames.add(99);return 99}
    if(op.cancelFrame)return frames.delete(op.cancelFrame)
    if(op.animate){assert.equal(op.animate[2],23);return 10}
    if(op.pauseAnimation)return true
    if(op.releaseAnimations){releases.push(op.releaseAnimations);return true}
    throw Error("Unexpected operation "+raw)
  }
  const clock=vm.runInNewContext(source+"\n__newTimers()",{
    __rvHost:(...args)=>JSON.stringify(host(...args))
  })
  const scope=clock.scope(fn=>{dispose=fn})
  const clipboard=scope.navigator.clipboard
  const read=clipboard.readText()
  const timer=clock.entries()[0][0]
  scope.clearTimeout(timer)
  await assert.rejects(clipboard.readText(),/busy/)
  result={Ok:"hello"}
  clock.tick(timer)
  assert.equal(await read,"hello")
  const write=clipboard.writeText("done")
  assert.deepEqual(command,["writeText","done"])
  result={Ok:null}
  clock.tick(clock.entries()[0][0])
  assert.equal(await write,undefined)
  const pending=clipboard.readText()
  const el=scope.document.getElementById("1")
  assert(el.animate([{opacity:0},{opacity:1}],10).pause())
  scope.document.defaultView.requestAnimationFrame(()=>assert.fail("late frame"))
  dispose()
  await assert.rejects(pending,/disposed/)
  assert.equal(command,null)
  assert.equal(frames.size,0)
  assert.deepEqual(releases,[23])
  assert.equal(clock.entries().length,0)
}
lifecycle().then(()=>console.log("Identity, timers, clipboard, animation and frame disposal passed"),e=>{
  console.error(e)
  process.exitCode=1
})
