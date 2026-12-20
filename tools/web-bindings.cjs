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
    if(op==="childCount")return active.size?1:0
    if("object"===typeof op&&"childAt" in op)return active.size&&op.childAt===0?["2"]:[]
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
  assert.equal(a.classList.value,"editor")
  assert.equal(Array.from(a.classList.entries())[0][1],"editor")
  assert(!("once" in scope || "delay" in scope))
  const other=clock.scope().document.getElementById("1")
  assert(a.contains(other)&&other.isSameNode(a))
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
  assert(0 in children)
  assert(Object.keys(children).includes("0"))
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
// Mixed scripts close the native scope even if their initial snapshot throws.
function failedMount(){
  const bridge=fs.readFileSync(require.resolve("../crates/ruvue-compiler/src/bridge.js"),"utf8")
  let cancelled=false
  const context=vm.createContext({__rvHost:(name,token,raw)=>{
    if(name==="subscription")return "1"
    const op=JSON.parse(raw)
    if(op.requestFrame)return "7"
    if(op.cancelFrame===7){cancelled=true;return "null"}
    throw Error(raw)
  }})
  vm.runInContext(bridge,context)
  const registry=fs.readFileSync(require.resolve("../crates/ruvue-backend-ruvis/src/emit/script_instances.js"),"utf8")
  context.__context=()=>({})
  vm.runInContext(registry.replace("/* @exposed */","[]"),context)
  const clock=vm.runInContext(source+"\n__newTimers(()=>{})",context)
  context.__rvInstall(0,()=>function(props,ctx,id,update,native){
    const scope=clock.scope(fn=>native.listeners.add(fn))
    scope.document.defaultView.requestAnimationFrame(()=>{})
    return {projection(){},snapshot(){throw Error("first snapshot failed")}}
  })
  assert.throws(()=>context.__rvMount(1,0,null,0,false),/first snapshot failed/)
  assert.equal(context.__rvLiveInstances(),"[]")
  assert(cancelled)
  assert.equal(clock.entries().length,0)
}
failedMount()
function batch(){
  let n=0,records=0,drains=0,delivered=0,dispose,media=false,visible=true
  const calls=[]
  const host=(name,token,raw)=>{
    if(name==="subscription")return 4
    if(name==="environment")return {hidden:!visible,focused:true}
    const op=JSON.parse(raw)
    if(op.byId)return [op.byId]
    if(op.media)return media
    if(op.scrollBy){assert.deepEqual(op.scrollBy,{top:10,behavior:"smooth"});return true}
    if(op==="checked")return false
    if(op==="indeterminate")return true
    if(op.context===null)return true
    if(op.requestFrame)return ++n
    if(op.observe)return ++records
    if(op.cancelFrame || op.unobserve)return true
    if(op.drain){
      drains++
      assert.equal(op.drain,4)
      return [Array.from({length:n},(_,i)=>[i+1,42]),Array.from({length:records},(_,i)=>[i+1,{rect:{width:1,height:2}}])]
    }
    throw Error(raw)
  }
  const clock=vm.runInNewContext(source+"\n__newTimers()",{
    __rvHost:(...args)=>JSON.stringify(host(...args))
  })
  const scope=clock.scope(fn=>dispose=fn),doc=scope.document,w=doc.defaultView
  const other=clock.scope().document.defaultView
  const canvas=doc.getElementById("1")
  assert(canvas.getContext("2d"))
  assert.equal(canvas.checked,false)
  assert.equal(canvas.indeterminate,true)
  assert(canvas.scrollBy({top:10,behavior:"smooth"}))
  assert.equal(canvas.scrollBy({top:Infinity}),false)
  const io=new w.IntersectionObserver(()=>{},{threshold:[1,0.5,0]})
  assert.deepEqual(Array.from(io.thresholds),[0,0.5,1])
  assert.throws(()=>new w.IntersectionObserver(()=>{},{threshold:1.1}),/threshold/)
  const ro=new w.ResizeObserver(entries=>{delivered+=entries.length;ro.disconnect()})
  for(let i=1;i<=512;i++)ro.observe(doc.getElementById(String(i)))
  const peer=clock.scope().document.getElementById("1")
  ro.observe(peer)
  assert.equal(records,512)
  ro.unobserve(peer)
  ro.observe(canvas)
  for(let i=1;i<=256;i++){
    const id=w.requestAnimationFrame(time=>{assert.equal(time,42);calls.push(i)})
    if(i===3)other.cancelAnimationFrame(id)
  }
  const mq=w.matchMedia("(min-width: 10px)")
  let changes=0
  mq.addEventListener("change",e=>{assert.equal(e.matches,true);changes++})
  doc.addEventListener("visibilitychange",()=>changes++)
  visible=false;media=true
  assert.equal(clock.entries().length,1)
  clock.tick(clock.entries()[0][0])
  assert.equal(changes,2)
  assert.equal(drains,1)
  assert.equal(delivered,512)
  assert.equal(calls.length,255)
  assert(!calls.includes(3))
  dispose()
  assert.equal(canvas.getContext("2d"),null)
  assert.equal(clock.entries().length,0)
}
batch()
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
    if(op.requestFrame){frames.add(99);return 99}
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

// No deadline for Web subscriptions. One native ready signal drives one batch.
function readiness(){
  let dispose,width=10,serial=0,reads=0
  const pending=new Set()
  const clock=vm.runInNewContext(source+"\n__newTimers()",{
    __rvHost:(name,_,raw)=>{
      if(name==="viewport"){reads++;return JSON.stringify({logical:[width,20]})}
      if(name==="environment")return '{"focused":true}'
      if(name==="subscription")return "12"
      const op=JSON.parse(raw)
      if(op.requestFrame){pending.add(++serial);return String(serial)}
      if(op.cancelFrame)return JSON.stringify(pending.delete(op.cancelFrame))
      if(op.drain){pending.delete(1);return "[[[1,7]],[]]"}
      throw Error(raw)
    }
  })
  const w=clock.scope(fn=>dispose=fn).document.defaultView
  let seen=0
  function again(){
    assert.equal(this,w)
    if(++seen>2)throw Error("listener replayed")
    w.removeEventListener("resize",again)
    w.addEventListener("resize",again)
  }
  w.addEventListener("resize",again)
  const before=reads
  for(let i=0;i<1000;i++){
    assert.equal(clock.entries().length,1)
    assert.equal(clock.entries()[0][1],null)
  }
  assert.equal(reads,before)
  width++
  clock.tick(0)
  assert.equal(seen,1)
  const c=new w.AbortController()
  w.addEventListener("resize",()=>seen+=100,{signal:c.signal})
  c.abort("cancelled")
  assert.throws(()=>c.signal.throwIfAborted(),e=>e==="cancelled")
  w.addEventListener("resize",()=>{throw Error("test")},{once:true})
  let after=0
  w.addEventListener("resize",()=>after++)
  width++
  assert.throws(()=>clock.tick(0),/test/)
  assert.equal(after,1)
  assert.equal(seen,2)
  w.removeEventListener("resize",again)
  w.addEventListener("resize",dispose)
  w.addEventListener("resize",()=>after+=10)
  width++
  clock.tick(0)
  assert.equal(after,2)
  assert.equal(clock.entries().length,0)
  const v=clock.scope(fn=>dispose=fn).document.defaultView
  v.requestAnimationFrame(function(){assert.equal(this,v);dispose()})
  v.requestAnimationFrame(()=>assert.fail("delivery after dispose"))
  clock.tick(0)
  assert.equal(pending.size,0)
  assert.equal(clock.entries().length,0)
}
readiness()

function takeDuringFrame(retired){
  const clock=vm.runInNewContext(source+"\n__newTimers()",{
    __rvHost:(name,token,raw)=>{
      if(name==="subscription")return "1"
      const op=JSON.parse(raw)
      if(op.byId)return '["1"]'
      if(op.observe||op.requestFrame)return "1"
      if(op.drain)return retired?'[[[1,42]],[[1,null]]]':'[[[1,42]],[[1,{"rect":null,"isIntersecting":false}]]]'
      return "null"
    }
  })
  const doc=clock.scope().document,w=doc.defaultView
  const observer=new w.IntersectionObserver(()=>assert.fail("duplicate record"))
  observer.observe(doc.getElementById("a"))
  w.requestAnimationFrame(()=>{
    assert.equal(observer.takeRecords().length,retired?0:1)
    assert.equal(observer.takeRecords().length,0)
  })
  clock.tick(0)
  if(retired)assert.equal(clock.entries().length,0)
  observer.disconnect()
}
takeDuringFrame(true)
takeDuringFrame(false)
