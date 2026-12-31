// Exercise the actual binding with controlled host failures and no renderer.
const assert = require("node:assert/strict")
const fs = require("node:fs")
const vm = require("node:vm")
const constants = [...fs.readFileSync(require.resolve("../crates/ruvue-view/src/web.rs"),"utf8").matchAll(/(\w+):\s*\w+\s*=\s*(\d+),/g)].map(([,k,v])=>"const "+k+"="+v+";").join("")
const fragment=name=>fs.readFileSync(require.resolve("../crates/ruvue-backend-ruvis/src/emit/web/"+name+".js"),"utf8")
const core=fs.readFileSync(require.resolve("../crates/ruvue-compiler/src/event.js"),"utf8")
// Platform and constructed events use the same prototype. Keep a reference
// across listener failures to check that no active host control leaks out.
const listenerScript = fs.readFileSync(require.resolve("../crates/ruvue-compiler/src/listener.js"),"utf8")
for (const WeakRef of [globalThis.WeakRef, undefined]) {
  const calls=[]
  let identity="first"
  const {Event,CustomEvent,invoke,interfaces,brand}=vm.runInNewContext(core+listenerScript+
    "\n;({...__rvEventCore,invoke:__rvInvokeListener})",{
    WeakRef, __rvHost:()=>"10", __rvEventControl(key){
      if(key==="identity")return identity
      calls.push(key)
      return key==="preventDefault"
    }
  })
  const run=fn=>invoke(fn,0,{type:"click",eventPhase:2,bubbles:true,cancelable:true,
    composed:true,timeStamp:12,isTrusted:true,defaultPrevented:false,clientX:24},
    "x","x",'[0,["x"],["18446744073709551615"]]','PointerEvent')
  const dispatch = require("../docs/reference/capabilities.json").scriptHost.scriptDispatch
  // Only Event subclasses are dispatchable. Check their contact objects separately.
  const {Touch,TouchList,...events}=interfaces
  assert.deepEqual(Object.keys(events).sort(),dispatch.defaultViewConstructors)
  const target=brand({},"EventTarget")
  const contact=new Touch({identifier:7,target,clientX:5})
  const touchEvent=new events.TouchEvent("touchstart",{touches:[contact],changedTouches:[contact]})
  assert(touchEvent.touches instanceof TouchList)
  assert.equal(Object.prototype.toString.call(contact),"[object Touch]")
  assert.equal(Object.prototype.toString.call(touchEvent.touches),"[object TouchList]")
  assert.equal(touchEvent.touches.item(0),contact)
  assert.equal(touchEvent.changedTouches[0].target,target)
  assert.equal(touchEvent.touches.item(1),null)
  assert.equal(touchEvent.targetTouches.length,0)
  assert.throws(()=>new TouchList(),{name:"TypeError"})
  assert.throws(()=>new Touch({identifier:7,target:{}}),{name:"TypeError"})
  assert.throws(()=>new events.TouchEvent("touchmove",{touches:[{}]}),{name:"TypeError"})
  for(const [name,Ctor] of Object.entries(events)){
    const e=new Ctor("probe",{formData:brand({},"FormData"),clientX:5,data:"x",bubbles:true})
    assert(e instanceof Event && e instanceof Ctor && e.bubbles && !e.isTrusted)
    assert.equal(e.constructor.name,name)
    if(e instanceof interfaces.MouseEvent)assert.equal(e.clientX,5)
    if(e instanceof interfaces.InputEvent)assert.equal(e.data,"x")
  }
  // Interface checks must survive prototype changes and work on platform events.
  const getter=(ctor,key)=>Object.getOwnPropertyDescriptor(ctor.prototype,key).get
  const readKey=getter(interfaces.KeyboardEvent,"key")
  const readButton=getter(interfaces.MouseEvent,"button")
  const readDetail=getter(CustomEvent,"detail")
  const forged=Object.setPrototypeOf(new Event("keydown"),interfaces.KeyboardEvent.prototype)
  const key=Object.setPrototypeOf(new interfaces.KeyboardEvent("test",{key:"M"}),null)
  assert.equal(readKey.call(key),"M")
  assert.throws(()=>readKey.call(forged),{name:"TypeError"})
  assert.throws(()=>readButton.call(key),{name:"TypeError"})
  run(event=>{
    assert.equal(readButton.call(event),0)
    assert.throws(()=>readKey.call(event),{name:"TypeError"})
    assert.throws(()=>readDetail.call(event),{name:"TypeError"})
  })
  let retained
  assert.throws(()=>run(event=>{
    retained=event
    assert(event instanceof interfaces.PointerEvent && event instanceof interfaces.MouseEvent)
    assert.equal(event.clientX,24)
    assert(event instanceof Event)
    assert(!(event instanceof CustomEvent))
    assert.equal(event.currentTarget,event.target)
    assert.equal(event.AT_TARGET,event.eventPhase)
    assert.equal(event.composedPath()[0],event.target)
    for (const key of ["type","target","clientX","isTrusted","defaultPrevented"])
      assert.equal(Reflect.set(event,key,null),false)
    event.stopPropagation()
    event.preventDefault()
    assert.equal(event.defaultPrevented,true)
    throw Error("listener failed")
  }),/listener failed/)
  assert.equal(retained.currentTarget,null)
  assert.equal(retained.eventPhase,Event.NONE)
  assert.equal(retained.composedPath().length,0)
  retained.stopImmediatePropagation()
  identity="second"
  run(event=>{
    assert.notEqual(retained,event)
    retained.preventDefault()
    assert.equal(event.defaultPrevented,false)
  })
  assert.deepEqual(calls,["stopPropagation","preventDefault"])
  for (const text of [false,true]) {
    identity="input-"+text
    invoke(e=>{
      assert.equal(e instanceof interfaces.InputEvent,text)
      assert.equal(e instanceof interfaces.UIEvent,text)
      assert.equal("inputType" in e,text)
      assert.equal(e.constructor,text?interfaces.InputEvent:Event)
    },0,{type:"input",eventPhase:2,...(text?{inputType:"insertText",data:"x"}:{target:{checked:true}})},
      "x","x",null,"InputEvent|Event")
  }
}
// A previous listener may have replaced or frozen the wrapper's prototype.
// Even without a new route snapshot, host fields come from private state.
function checkListenerIdentity(script,WeakRef,mode,path){
 const ctx=vm.runInNewContext(core+script+"\n;({...__rvEventCore,invoke:__rvInvokeListener})",{WeakRef,__rvEventControl:k=>k==="identity"?"event1":false})
 const fields={type:"click",button:0,clientX:24,eventPhase:2,isTrusted:true,defaultPrevented:false,bubbles:true,cancelable:true,composed:true}
 const send=f=>ctx.invoke(f,0,{...fields},"x","x",path,'PointerEvent')
 const read=(c,k,e)=>Object.getOwnPropertyDescriptor(c.prototype,k).get.call(e)
 let held,seen=0,hits=0
 send(e=>{
  held=e
  if(mode==="null"||mode==="frozen")Object.setPrototypeOf(e,null)
  if(mode==="frozen")Object.freeze(e)
  if(mode==="proxy")Object.setPrototypeOf(e,new Proxy({}, {get(){hits++;throw Error("user get trap")},has(){hits++;throw Error("user has trap")}}))
 })
 send(e=>{
   seen++
   assert.equal(e,held)
   assert.equal(read(ctx.Event,"eventPhase",e),2)
   assert.equal(read(ctx.interfaces.MouseEvent,"clientX",e),24)
   assert.equal(read(ctx.Event,"currentTarget",e).id,"x")
   assert.equal(e.isTrusted,true)
 })
 assert.equal(seen,1)
 assert.equal(hits,0)
 assert.equal(read(ctx.Event,"currentTarget",held),null)
 assert.equal(read(ctx.Event,"eventPhase",held),0)
 assert.deepEqual([...ctx.Event.prototype.composedPath.call(held)],[])
}
for(const path of [null,'[0,["x"],["1"]]'])for(const weak of [WeakRef,undefined]) for(const mode of ["control","null","frozen","proxy"]){
  checkListenerIdentity(listenerScript,weak,mode,path)
}
const {localPropagation,documentOnlyEvent,defaultPassiveTypes} = require("../docs/reference/capabilities.json").eventContract
assert.deepEqual(defaultPassiveTypes,["wheel","mousewheel","touchstart","touchmove"])
assert.equal(documentOnlyEvent,"load")
assert(Array.isArray(localPropagation))
const source=core+fragment("scheduler").replace(/\/\*WEB:(\w+)\*\//g,(_,name)=>fragment(name)).replace("/*WEB_CONSTANTS*/",constants).replace("/*WEB_LOCAL_PROPAGATION*/","const localPropagation="+JSON.stringify(localPropagation)+",documentOnlyEvent="+JSON.stringify(documentOnlyEvent)+",defaultPassiveTypes="+JSON.stringify(defaultPassiveTypes)+",exceptionCodes="+JSON.stringify(require("../docs/reference/capabilities.json").scriptHost.document.exceptionCodes)+";")
// Omitted passive is target- and case-sensitive. Explicit false always wins.
{
  const errors=[]
  const clock=vm.runInNewContext(source+"\n__newTimers()",{__rvHost(name,info){
    if(name==="now")return "17"
    errors.push([name,info])
    throw Error(name)
  }})
  const doc=clock.scope().document,w=doc.defaultView
  const local=new w.EventTarget(),signal=new w.AbortController().signal
  for(const target of [doc,w,local,signal])for(const type of [...defaultPassiveTypes,"Wheel","click"]){
    for(const capture of [true,false])for(const passive of [undefined,false,true]){
      const expected=passive??((target===doc||target===w)&&defaultPassiveTypes.includes(type))
      const cancel=e=>e.preventDefault()
      target.addEventListener(type,cancel,{capture,passive})
      target.addEventListener(type,cancel,{capture,passive:!expected})
      assert.equal(target.dispatchEvent(new w.Event(type,{cancelable:true})),expected)
      target.removeEventListener(type,cancel,capture)
      assert.equal(target.dispatchEvent(new w.Event(type,{cancelable:true})),true)
    }
  }
  assert.deepEqual(errors,[])
}
// Borrow from a different scope. The once listener aborts its own signal
// and dispatches again with the opposite passive setting. The outer event
// must keep its original cancellation rules.
{
  let count=0
  for(const WeakRef of [globalThis.WeakRef,undefined]){
    const errors=[]
    const clock=vm.runInNewContext(source+"\n__newTimers()",{WeakRef,__rvHost(name,arg){
      if(name==="now")return "17"
      errors.push([name,arg])
      throw Error(name)
    }})
    const proto=clock.scope().document.defaultView.EventTarget.prototype
    const doc=clock.scope().document,w=doc.defaultView
    for(const target of [doc,w,new w.EventTarget(),new w.AbortController().signal]){
      for(const type of [...defaultPassiveTypes,"Wheel","click"]){
        for(const capture of [true,false])for(const value of [undefined,false,true,null]){
          const passive=value===undefined?(target===doc||target===w)&&defaultPassiveTypes.includes(type):!!value
          const log=[],ctrl=new w.AbortController()
          const options={
            get capture(){log.push("capture");return capture},
            get once(){log.push("once");return true},
            get passive(){log.push("passive");return value},
            get signal(){log.push("signal");return ctrl.signal}
          }
          function second(e){log.push("inner");e.preventDefault()}
          function first(e){
            log.push("callback")
            assert.equal(this,target)
            assert.equal(e.currentTarget,target)
            target.addEventListener(type,second,{capture,passive:!passive,once:true})
            ctrl.abort()
            const inner=new w.Event(type,{cancelable:true})
            assert.equal(proto.dispatchEvent.call(target,inner),!passive)
            assert.equal(inner.currentTarget,null)
            e.preventDefault()
            log.push("outer")
          }
          proto.addEventListener.call(target,type,first,options)
          const outer=new w.Event(type,{cancelable:true})
          assert.equal(target.dispatchEvent(outer),passive)
          assert.equal(outer.defaultPrevented,!passive)
          assert.equal(outer.currentTarget,null)
          assert.equal(outer.eventPhase,0)
          proto.removeEventListener.call(target,type,first,options)
          assert.equal(target.dispatchEvent(new w.Event(type,{cancelable:true})),true)
          assert.deepEqual(log,["capture","once","passive","signal","callback","inner","outer","capture"])
          count++
        }
      }
    }
    assert.deepEqual(errors,[])
  }
  assert.equal(count,384)
}
// EventTarget methods must use the receiver's registration and cleanup scope.
for(const WeakRef of [globalThis.WeakRef,undefined]){
  let subscribed=false
  const errors=[]
  const clock=vm.runInNewContext(source+"\n__newTimers()",{WeakRef,__rvHost(name,id,raw){
    if(name==="now")return "17"
    if(name==="reportException"){errors.push(id);return "null"}
    if(name==="subscription")return "1"
    if(name==="subscribed")return JSON.stringify(subscribed)
    if(name==="unsubscribe"){subscribed=false;return "null"}
    assert.equal(name,"web")
    const op=JSON.parse(raw)
    if(op.byId)return '["1"]'
    if(op.media)return "true"
    if(op.subscribeScript){subscribed=true;return '"123"'}
    if(op.eventPath)return '[["1"],[[1,true,1],[0,true,2],[0,false,2]],false,false]'
    if(op.scriptPhase)return subscribed&&!op.scriptPhase[1]?'["123"]':'[]'
    throw Error(raw)
  }})
  let dispose
  const a=clock.scope().document.defaultView,doc=clock.scope(cb=>{dispose=cb}).document,b=doc.defaultView
  const proto=a.EventTarget.prototype
  const targets=[new a.EventTarget(),new b.EventTarget(),new b.AbortController().signal,
      doc.getElementById("port"),doc,b,b.matchMedia("all")]
  for(const target of targets){
    const seen=[]
    function listener(e){
      assert.equal(this,target)
      assert.equal(e.target,target)
      assert.equal(e.currentTarget,target)
      seen.push(e.eventPhase)
      e.preventDefault()
    }
    const event=new b.Event("notify",{cancelable:true})
    proto.addEventListener.call(target,"notify",listener)
    target.addEventListener("notify",listener)
    assert.equal(proto.dispatchEvent.call(target,event),false)
    assert.equal(event.currentTarget,null)
    proto.removeEventListener.call(target,"notify",listener)
    assert.equal(target.dispatchEvent(new a.Event("notify",{cancelable:true})),true)
    assert.deepEqual(seen,[2])
  }
  const local=targets[1]
  let hit=0
  Object.setPrototypeOf(local,null)
  for(const key of ["addEventListener","removeEventListener","dispatchEvent"]){
    Object.defineProperty(local,key,{get(){throw Error("unexpected surface lookup")}})
    for(const fake of [{},Object.create(proto),new Proxy(local,{})])
      assert.throws(()=>proto[key].call(fake,...(key==="dispatchEvent"?[new a.Event("notify")]:["notify",()=>{}])),{name:"TypeError"})
  }
  proto.addEventListener.call(local,"notify",()=>hit++)
  proto.dispatchEvent.call(local,new b.Event("notify"))
  dispose()
  proto.dispatchEvent.call(local,new a.Event("notify"))
  assert.equal(hit,1)
  assert.deepEqual(errors,[])
}


// An aborted signal removes its own registration, even after once and re-registration.
{
let checked=0
for(const WeakRef of [globalThis.WeakRef,undefined]){
 const errors=[]
 const clock=vm.runInNewContext(source+"\n__newTimers()",{WeakRef,__rvHost(name,id,raw){
  if(name==="now")return "10"
  if(name==="reportException"){errors.push(id);return "null"}
  if(name==="web"&&JSON.parse(raw).media)return 'true'
  throw Error(name)
 }})
 for(const kind of ["local","signal","doc","win","query"])for(const capture of [true,false])for(const mode of ["once","remove","duplicate"]){
  const a=clock.scope(()=>{}).document.defaultView,doc=clock.scope(()=>{}).document,b=doc.defaultView
  const t=({local:new b.EventTarget(),signal:new b.AbortController().signal,doc:doc,win:b,query:b.matchMedia("all")})[kind]
  const old=new a.AbortController(),fresh=new b.AbortController(),p=a.EventTarget.prototype
  const history=[]
  const fire=()=>p.dispatchEvent.call(t,new a.Event("edge",{cancelable:true}))
  function cb(e){
   assert.equal(e.currentTarget,t)
   history.push(history.length)
   if(mode==="once"&&history.length===1){
    p.addEventListener.call(t,"edge",cb,{capture,signal:fresh.signal})
    old.abort()
    assert.equal(fire(),false)
   }
   e.preventDefault()
  }
  p.addEventListener.call(t,"edge",cb,{once:mode==="once",capture,signal:old.signal})
  if(mode==="remove"){
   t.removeEventListener("edge",cb,capture)
   t.addEventListener("edge",cb,{capture,signal:fresh.signal})
   old.abort()
  }
  if(mode==="duplicate"){
   t.addEventListener("edge",cb,{capture,once:true,signal:fresh.signal})
   fresh.abort()
  }
  assert.equal(fire(),false)
  assert.equal(fire(),false)
  old.abort();fresh.abort()
  assert.equal(fire(),true)
  assert.deepEqual(errors,[])
  assert.equal(history.length,mode==="once"?3:2)
  checked++
 }
}
assert.equal(checked,60)
}

// Check listener snapshots, stop flags and passive cleanup after an exception.
{
let checks=0
for(const WeakRef of [globalThis.WeakRef,undefined]){
 const errors=[]
 const clock=vm.runInNewContext(source+"\n__newTimers()",{
   WeakRef,__rvHost(name,info){if(name==="now")return "17";if(name==="reportException"){errors.push(info);return "null"}throw Error(name)}
 })
 const parent=clock.scope().document.defaultView, child=clock.scope().document.defaultView
 for(const passive of [true,false])for(const cancelable of [true,false])for(const behavior of ["normal","stop","immediate","abort"])for(const capture of [false,true]){
   const bus=new parent.EventTarget(), controller=new child.AbortController()
   const trace=[], start=errors.length
   const outer=new child.Event("a",{cancelable}), nested=new parent.Event("a",{cancelable:true})
   function added(e){trace.push(e===nested?'n-added':'o-added')}
   const first={get handleEvent(){
     trace.push('once')
     return function(e){
       assert.equal(e,outer);assert.equal(this,first)
       bus.addEventListener('a',added)
       if(behavior==='stop')e.stopPropagation()
       if(behavior==='immediate')e.stopImmediatePropagation()
       if(behavior==='abort')controller.abort()
       assert.equal(bus.dispatchEvent(nested),behavior==='abort')
       e.preventDefault()
       throw new Error('deliberate')
     }
   }}
   bus.addEventListener('a',first,{capture,once:true,passive})
   bus.addEventListener('a',e=>{trace.push(e===nested?'n-tail':'o-tail');if(e===nested)e.preventDefault()},{signal:controller.signal})
   const permitted=passive||!cancelable
   assert.equal(bus.dispatchEvent(outer),permitted)
   assert.equal(errors.length,start+1);assert.match(String(errors[start]),/deliberate/)
   const expected=['once']
   if(behavior!=='abort')expected.push('n-tail')
   expected.push('n-added')
   if(behavior!=='immediate'&&(!capture||behavior!=='stop')){
     if(behavior!=='abort')expected.push('o-tail')
     if(capture)expected.push('o-added')
   }
   assert.deepEqual(trace,expected)
   for(const ev of [outer,nested]){assert.equal(ev.currentTarget,null);assert.equal(ev.eventPhase,0);assert.equal(ev.composedPath().length,0)}
   trace.length=0
   assert.equal(bus.dispatchEvent(outer),permitted)
   assert.deepEqual(trace,behavior==='abort'?['o-added']:['o-tail','o-added'])
   checks++
 }
}
assert.equal(checks,64)
}
// DOM inner invoke reports callback errors and continues. Web IDL looks up
// handleEvent on each invocation and discards an EventListener's return value.
for(const WeakRef of [globalThis.WeakRef,undefined]){
  const errors=[]
  const clock=vm.runInNewContext(source+"\n__newTimers()",{
    WeakRef,__rvHost(name,info){
      if(name==="now")return "17"
      if(name==="reportException"){errors.push(info);return "null"}
      throw Error(name)
    }
  })
  const w=clock.scope().document.defaultView
  for(const signal of [false,true])for(const capture of [false,true])
  for(const passive of [false,true])for(const once of [false,true])
  for(const mode of ["getter","missing","throw","return","fn"]){
    const t=signal?new w.AbortController().signal:new w.EventTarget()
    const event=new w.Event("check",{cancelable:true}), trace=[]
    const result={get then(){trace.push("unexpected then")}}
    function callback(e){
      trace.push(this===(mode==="fn"?t:listener)&&e===event)
      e.preventDefault()
      if(mode==="throw")throw Error("callback failed")
      return result
    }
    const listener=mode==="fn"?callback:{get handleEvent(){
      trace.push("lookup")
      if(mode==="getter")throw Error("lookup failed")
      return mode==="missing"?null:callback
    }}
    t.addEventListener("check",listener,{capture,passive,once})
    t.addEventListener("check",e=>trace.push([e.defaultPrevented,e.currentTarget===t,e.eventPhase]))
    const called=mode!=="getter"&&mode!=="missing"
    const canceled=called&&!passive
    const failure={getter:/lookup failed/,missing:/TypeError/,throw:/callback failed/}[mode]
    for(const registered of [true,!once]){
      trace.length=0
      errors.length=0
      assert.equal(t.dispatchEvent(event),!canceled)
      const expected=[]
      if(registered&&mode!=="fn")expected.push("lookup")
      if(registered&&called)expected.push(true)
      expected.push([canceled,true,2])
      assert.deepEqual(trace,expected)
      assert.equal(errors.length,registered&&failure?1:0)
      if(errors.length)assert.match(String(errors[0]),failure)
      assert.equal(event.currentTarget,null)
      assert.equal(event.eventPhase,0)
      assert.equal(event.composedPath().length,0)
    }
  }
}
// Script dispatch during a platform callback uses the constructed event
// directly. Only the platform edge consults the native identity provider.
for(const WeakRef of [globalThis.WeakRef,undefined]){
  let identityReads=0
  const seen=[],errors=[]
  const ctx={WeakRef,__rvEventControl(key){
    assert.equal(key,"identity")
    identityReads++
    return "outer"
  },__rvHost(name,token,raw){
    if(name==="now")return "17"
    if(name==="reportException"){errors.push(token);return "null"}
    if(name==="subscription")return "1"
    if(name==="subscribed")return "true"
    assert.equal(name,"web")
    const op=JSON.parse(raw)
    if(op.byId)return '["1"]'
    if(op.subscribeEnvironment)return '"901"'
    if(op.eventPath)return '[["1"],[[1,true,1],[0,true,2],[0,false,2],[1,false,3]],false,false]'
    if(op.scriptPhase)return '[]'
    if(op.environmentPhase)return op.environmentPhase[1]?'[]':'["901"]'
    throw Error(raw)
  }}
  const {clock,invoke}=vm.runInNewContext(source+"\n"+listenerScript+
    "\n;({clock:__newTimers(),invoke:__rvInvokeListener})",ctx)
  const doc=clock.scope(()=>{}).document
  const el=doc.getElementById("leaf")
  const inner=new doc.defaultView.Event("probe",{bubbles:true,cancelable:true})
  doc.addEventListener("probe",e=>{
    seen.push([e===inner,e.target===el,e.currentTarget===doc,e.eventPhase,e.isTrusted])
    assert.throws(()=>el.dispatchEvent(e),{name:"InvalidStateError"})
    assert.throws(()=>el.dispatchEvent(first),{name:"InvalidStateError"})
    e.preventDefault()
    throw Error("nested listener")
  })
  const send=(phase,fn)=>invoke(fn,0,{type:"click",eventPhase:phase,isTrusted:true,
    defaultPrevented:false,bubbles:true,cancelable:true},"leaf",phase===2?"leaf":"parent",JSON.stringify([phase===2?0:1,["leaf","parent"],["1","2"]]),"PointerEvent")
  let first
  send(2,e=>{
    first=e
    const target=e.target
    assert.equal(el.dispatchEvent(inner),false)
    assert.equal(inner.currentTarget,null)
    assert.equal(inner.eventPhase,0)
    assert.equal(inner.defaultPrevented,true)
    assert.equal(inner.target,el)
    assert.equal(inner.composedPath().length,0)
    assert.equal(e.eventPhase,2)
    assert.equal(e.currentTarget,target)
    assert.equal(e.target,target)
    assert.equal(e.isTrusted,true)
    assert.equal(e.defaultPrevented,false)
  })
  send(3,e=>{assert.equal(e,first);assert.equal(e.currentTarget.id,"parent")})
  assert.equal(identityReads,2)
  assert.deepEqual(seen,[[true,true,true,3,false]])
  assert.equal(errors.length,1)
  assert.match(String(errors[0]),/nested listener/)
  assert.equal(first.eventPhase,0)
}
{
  let error=null
  const clock=vm.runInNewContext(source+"\n__newTimers()",{
    __rvHost(name,_,raw){
      if(name==="subscription")return "1"
      if(name==="frameLimit"){error=name;return "null"}
      if(name==="takeWebError"){const e=error;error=null;return JSON.stringify(e)}
      if(name==="viewport")return "null"
      if(name==="now")return "17"
      if(name==="web"&&JSON.parse(raw).requestFrame)return "null"
      throw Error(name)
    }
  })
  let dispose, calls=0
  const a=clock.scope(fn=>dispose=fn).document.defaultView
  const scope=clock.scope(()=>{})
  const b=scope.document.defaultView
  const ids=Array.from({length:256},()=>b.requestAnimationFrame(()=>assert.fail("cancelled")))
  assert.equal(new Set(ids).size,256)
  assert.equal(b.requestAnimationFrame(()=>{}),null)
  assert.equal(scope.takeWebError(),"frameLimit")
  assert.equal(scope.takeWebError(),null)
  for(const id of ids)b.cancelAnimationFrame(id)
  const cancelled=a.requestAnimationFrame(()=>assert.fail("cancelled before mount"))
  b.cancelAnimationFrame(cancelled)
  a.requestAnimationFrame(()=>assert.fail("disposed before mount"))
  b.requestAnimationFrame(function(t){assert.equal(t,17);assert.equal(this,b);calls++})
  dispose()
  const mask=clock.entries()[1]
  assert.notEqual(mask,0)
  clock.flush(mask)
  clock.flush(mask)
  assert.equal(calls,1)
  assert.equal(clock.entries()[1],0)
}
for (const WeakRef of [globalThis.WeakRef, undefined]) {
  const errors=[]
  const clock=vm.runInNewContext(source+"\n__newTimers()",{
    WeakRef, __rvHost(name, message){
      if(name==="now")return "17"
      if(name==="reportException"){errors.push(message);return "null"}
      throw Error(name)
    }
  })
  let dispose
  const child=clock.scope(fn=>dispose=fn).document.defaultView
  const parent=clock.scope().document.defaultView
  // Controller identity is shared across scopes, independent of public properties.
  const control=new child.AbortController()
  const original=control.signal
  const decoy=new parent.AbortController()
  const getter=Object.getOwnPropertyDescriptor(parent.AbortController.prototype,"signal").get
  assert.equal(getter.call(control),original)
  const abort=parent.AbortController.prototype.abort
  let reads=0
  const fake={get signal(){reads++;return original}}
  assert.throws(()=>abort.call(fake,"forged"),{name:"TypeError"})
  assert.throws(()=>abort.call(new Proxy(control,{}),"proxy"),{name:"TypeError"})
  assert.equal(reads,0)
  assert.equal(original.aborted,false)
  const guarded=new parent.EventTarget()
  const trace=[]
  const combined=parent.AbortSignal.any([original,decoy.signal,original])
  original.addEventListener("abort",()=>trace.push("source:"+combined.aborted))
  combined.addEventListener("abort",()=>trace.push("derived:"+combined.reason))
  guarded.addEventListener("item",()=>{
    trace.push("first")
    abort.call(control,"remove")
    guarded.dispatchEvent(new parent.Event("item"))
  },{once:true})
  guarded.addEventListener("item",()=>trace.push("stale"),{signal:combined})
  guarded.addEventListener("item",()=>trace.push("keep"))
  Object.defineProperty(control,"signal",{value:decoy.signal})
  guarded.dispatchEvent(new child.Event("item"))
  control.abort("later")
  assert.equal(original.reason,"remove")
  assert.equal(decoy.signal.aborted,false)
  assert.deepEqual(trace,["first","source:true","derived:remove","keep","keep"])
  const bus=new child.EventTarget()
  assert(bus instanceof parent.EventTarget)
  // DOM dispatch cleanup clears both stop flags, but not cancellation.
  // Only the passive listener's event is protected during nested dispatch.
  for(const passive of [false,true]){
    const outer=new parent.Event("outer",{cancelable:true})
    const inner=new child.Event("inner",{cancelable:true})
    const steps=[]
    bus.addEventListener("inner",e=>{
      steps.push("inner")
      assert.throws(()=>bus.dispatchEvent(outer),{name:"InvalidStateError"})
      outer.preventDefault()
      outer.stopImmediatePropagation()
      e.preventDefault()
      throw Error("intentional nested failure")
    },{once:true})
    bus.addEventListener("inner",()=>steps.push("inner-tail"),{once:true})
    bus.addEventListener("outer",()=>{
      steps.push("outer")
      assert.equal(bus.dispatchEvent(inner),false)
      assert.equal(inner.currentTarget,null)
      assert.equal(outer.currentTarget,bus)
    },{once:true,passive})
    bus.addEventListener("outer",()=>steps.push("outer-tail"),{once:true})
    assert.equal(bus.dispatchEvent(outer),passive)
    assert.equal(errors.length,1)
    assert.match(errors.pop(),/intentional nested failure/)
    assert.deepEqual(steps,["outer","inner","inner-tail"])
    assert.equal(outer.currentTarget,null)
    assert.equal(outer.eventPhase,0)
    assert.equal(outer.composedPath().length,0)
    assert.equal(bus.dispatchEvent(outer),passive)
    assert.deepEqual(steps,["outer","inner","inner-tail","outer-tail"])
    outer.preventDefault()
    assert.equal(bus.dispatchEvent(outer),false)
  }
  const receivers=[]
  function callback(){receivers.push(this)}
  Object.defineProperty(callback,"call",{get(){throw Error("unexpected .call lookup")}})
  bus.addEventListener("receiver",callback,{once:true})
  bus.dispatchEvent(new parent.Event("receiver"))
  assert.equal(receivers.length,1)
  assert.equal(receivers[0],bus)
  const event=new parent.Event("test",{cancelable:true})
  const signal=new parent.AbortController()
  const runs=[]
  bus.addEventListener("test",()=>{
    runs.push("dispose")
    dispose()
    bus.addEventListener("test",e=>{runs.push("new");e.preventDefault()},{once:true})
  },{capture:true})
  bus.addEventListener("test",()=>runs.push("stale capture"),{capture:true})
  bus.addEventListener("test",()=>runs.push("stale bubble"),{signal:signal.signal})
  assert.equal(bus.dispatchEvent(event),true)
  assert.deepEqual(runs,["dispose"])
  signal.abort()
  assert.equal(bus.dispatchEvent(event),false)
  assert.equal(bus.dispatchEvent(new parent.Event("test")),true)
  assert.deepEqual(runs,["dispose","new"])
  assert.deepEqual(errors,[])
}
// SubscribeScript returns a decimal Router token, distinct from the worker
// subscription ID. Adjacent u64 values must not alias via Number coercion.
const routerToken = id => String(9007199254740991n + BigInt(id))
function subscribeScript(active, args) {
  const id=args[3]
  assert(!active.has(id))
  active.add(id)
  return routerToken(id)
}
for (const WeakRef of [globalThis.WeakRef, undefined]) {
  const active = new Set()
  let next = 0, fail = false, disposed
  function invoke(name, token, raw) {
    if (name === "subscription") return ++next
    if (name === "subscribed") return active.has(Number(token))
    if (name === "unsubscribe") return active.delete(Number(token))
    assert.equal(name, "web")
    const op = JSON.parse(raw)
    if(op==="overlayGeometry")return String(token)==="1"?{side:"left",anchor:{x:30,y:7,width:10,height:5},bounds:{x:0.25,y:3,width:25,height:19}}:null
    if(op==="selectedOverlayCandidate")return String(token)==="1"?{index:6,side:"top",align:"center"}:null
    if(op==="childCount")return active.size?1:0
    if("object"===typeof op&&"childAt" in op)return active.size&&op.childAt===0?["2"]:[]
    if(op==="children")return active.size?["2"]:[]
    if(op==="localName")return String(token)==="3"?"div":"input"
    if(op.attribute==="type")return String(token)==="2"?"checkbox":null
    if(op==="classes")return ["editor"]
    if (op.byId) return [op.byId]
    if (op.disconnected) return op.disconnected.filter(id => id !== "1")
    if (op.subscribeScript) {
      if (fail) return null
      return subscribeScript(active, op.subscribeScript)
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
  assert.equal(a.getAttribute("type"), null)
  assert.equal(a.type, "text")
  assert.equal(find(2).type, "checkbox")
  assert.equal(find(3).type, "")
  assert.equal(Reflect.set(a, "type", "radio"), false)
  assert.equal(a.focus, find(2).focus)
  assert.deepEqual({...a.selectedOverlayCandidate()}, {index:6,side:"top",align:"center"})
  assert.equal(find(2).selectedOverlayCandidate(), null)
  assert.equal(find(2).overlayGeometry(), null)
  assert.equal(a.overlayGeometry().anchor.width, 10)
  assert.equal(a.overlayGeometry().bounds.x, 0.25)
  assert.equal(a.overlayGeometry().side, "left")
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
  assert.equal(a.addEventListener("click", fn),undefined)
  assert.equal(find(1).addEventListener("click", fn),undefined)
  const order=[]
  const options={
    get signal(){order.push("signal");return undefined},
    get passive(){order.push("passive");return true},
    get once(){order.push("once");return true},
    get capture(){order.push("capture");return false}
  }
  const invalid=error=>error.name==="TypeError"
  assert.throws(()=>a.addEventListener("click"),invalid)
  assert.throws(()=>a.removeEventListener("click"),invalid)
  assert.throws(()=>a.addEventListener(Symbol(),fn),invalid)
  assert.throws(()=>a.addEventListener("click",false,options),invalid)
  assert.throws(()=>a.addEventListener("click",fn,{signal:null}),invalid)
  assert.equal(a.addEventListener("click",fn,options),undefined)
  assert.equal(a.removeEventListener("click",null,options),undefined)
  assert.deepEqual(order,["capture","once","passive","signal","capture"])
  assert.equal(active.size,1)
  const internal=clock.entries()[1]
  scope.clearTimeout(internal)
  scope.clearInterval(internal)
  scope.cancel(internal)
  assert.notEqual(clock.entries()[1],0)
  const publicId=scope.setTimeout(fn,10)
  scope.clearInterval(publicId)
  assert.notEqual(clock.entries()[1],0)
  assert.equal(active.size, 1)
  assert.equal(children[0],find(2))
  assert(0 in children)
  assert(Object.keys(children).includes("0"))
  assert.equal(a.children,children)
  fail = true
  assert.equal(find(1).removeEventListener("click", fn),undefined)
  assert.equal(active.size, 0)
  assert.equal(a.addEventListener("click", fn), undefined)
  assert.equal(active.size,0)
  fail = false
  assert.equal(a.addEventListener("click", fn),undefined)
  assert.equal(a.removeEventListener("click",fn),undefined)
  assert.equal(a.addEventListener("click",fn,{once:true}),undefined)
  active.clear() // UI consumed once before the next worker tick
  assert.equal(a.addEventListener("click",fn,{once:true}),undefined)
  assert.equal(active.size,1)
  disposed()
  assert.equal(active.size, 0)
  assert.equal(clock.snapshot(),"[[],0]")
}
// Element dispatch must use the Router's per-phase snapshot even when
// its token order differs from insertion order in this VM.
for(const WeakRef of [globalThis.WeakRef,undefined]){
  const active=new Map(), calls=[], phases=[], errors=[]
  let next=0, dispose
  function host(name,token,raw){
    if(name==="now")return 17
    if(name==="subscription")return ++next
    if(name==="subscribed")return active.has(Number(token))
    if(name==="unsubscribe")return active.delete(Number(token))
    if(name==="reportException"){errors.push(token);return null}
    assert.equal(name,"web")
    const op=JSON.parse(raw)
    if(op.byId)return ["1"]
    if(op.subscribeEnvironment){
      const [type,capture,,id,,window]=op.subscribeEnvironment
      const key=String(9007199254740991n+BigInt(id))
      active.set(id,{type,capture,window,key})
      return key
    }
    if(op.eventPath)return [["1"],[[2,true,1],[1,true,1],[0,true,2],[0,false,2],[1,false,3],[2,false,3]],true,false]
    if(op.scriptPhase)return []
    if(op.environmentPhase){
      assert.equal(token,"0")
      const [type,capture,window]=op.environmentPhase
      phases.push([type,capture,window])
      return [...active.values()].filter(r=>r.type===type&&r.capture===capture&&r.window===window)
        .reverse().map(r=>r.key)
    }
    throw Error("Unexpected host operation "+raw)
  }
  const ctx={WeakRef,__rvHost:(...args)=>JSON.stringify(host(...args))}
  const clock=vm.runInNewContext(source.replace("/*WEB_PLATFORM*/",
    "const __rvDynamicInterfaces={click:'PointerEvent'}; globalThis.receive=__rvNotifyPlatform;")+"\n__newTimers()",ctx)
  const doc=clock.scope(fn=>dispose=fn).document, el=doc.getElementById("1"), win=doc.defaultView
  const stale=()=>calls.push("stale")
  const late=()=>calls.push("late")
  doc.addEventListener("click",()=>calls.push("first"))
  doc.addEventListener("click",stale)
  doc.addEventListener("click",function(e){
    calls.push(this===doc&&e.currentTarget===doc&&e.eventPhase===3?"once":"bad")
    doc.removeEventListener("click",stale)
    doc.addEventListener("click",late)
    e.preventDefault()
  },{once:true})
  win.addEventListener("click",e=>calls.push(e.currentTarget===win&&e.eventPhase===1?"capture":"bad"),true)
  const fire=()=>el.dispatchEvent(new win.Event("click",{bubbles:true,cancelable:true}))
  assert.equal(fire(),false)
  assert.equal(fire(),true)
  assert.deepEqual(calls,["capture","once","first","capture","late","first"])
  assert.deepEqual(phases,Array(2).fill([["click",true,true],["click",true,false],["click",false,false],["click",false,true]]).flat())
  calls.length=0
  doc.addEventListener("click",e=>{
    calls.push("outer")
    e.preventDefault()
    e.stopImmediatePropagation()
    doc.addEventListener("click",()=>calls.push("nested"),{once:true})
    assert.equal(fire(),true)
  },{once:true,passive:true})
  assert.equal(fire(),true)
  assert.deepEqual(calls,["capture","outer","capture","nested","late","first"])
  calls.length=0
  // Direct document dispatch keeps its local target and registration order.
  assert.equal(doc.dispatchEvent(new win.Event("click")),true)
  assert.deepEqual(calls,["capture","first","late"])
  // Model a consumed native once token before delivery in this worker.
  // The original callback may still be pending while a replacement is live.
  for(const target of [doc,win]){
    for(const capture of [false,true]){
      for(const action of ["dispatch","direct","remove","abort","inflight"]){
        const ctrl=new win.AbortController()
        const results=[]
        const fn=e=>results.push(e.detail)
        const listen=()=>target.addEventListener("click",fn,{capture,once:true,signal:ctrl.signal})
        listen()
        const retired=next
        assert(active.delete(retired))
        listen()
        const replacement=next
        assert.notEqual(retired,replacement)
        listen()
        assert.equal(next,replacement)
        if(action==="remove")target.removeEventListener("click",fn,capture)
        if(action==="abort")ctrl.abort()
        if(action==="inflight"){
          const pending=new win.CustomEvent("click",{detail:"pending"})
          ctx.receive.__rvRow(String(retired),pending)
          ctx.receive.__rvRow(String(retired),pending)
          assert.deepEqual(results,["pending"])
          assert(active.has(replacement))
          results.length=0
        }
        const node=action==="dispatch"?el:target
        for(const detail of ["first","again"]){
          node.dispatchEvent(new win.CustomEvent("click",{detail,bubbles:true}))
        }
        assert.deepEqual(results,action==="remove"||action==="abort"?[]:["first"])
        assert(!active.has(replacement))
        ctrl.abort()
      }
    }
  }
  assert.deepEqual(errors,[])
  dispose()
  assert.equal(active.size,0)
}
// Model the UI consuming a once listener before the worker releases its row.
// Both records use the same callback, element and event name. The two decimal
// Router tokens intentionally round to the same Number.
for (const WeakRef of [globalThis.WeakRef, undefined]) {
  const active=new Set(), tokens=new Map(), retired=[], calls=[], errors=[]
  let next=0, dispose
  function host(name, token, raw) {
    if(name==="now")return 17
    if(name==="subscription")return ++next
    if(name==="subscribed")return active.has(Number(token))
    if(name==="unsubscribe")return active.delete(Number(token))
    if(name==="reportException"){errors.push(token);return null}
    if(name==="retiredSubscriptions"){
      const ids=JSON.parse(token).filter(id=>!active.has(id))
      retired.push(...ids)
      return ids
    }
    assert.equal(name,"web")
    const op=JSON.parse(raw)
    if(op.byId)return ["1"]
    if(op.subscribeScript){
      const id=op.subscribeScript[3]
      assert.deepEqual(op.subscribeScript,["notify",false,true,id,false])
      const key=subscribeScript(active,op.subscribeScript)
      tokens.set(id,key)
      return key
    }
    if(op.eventPath)return [["1"],[[0,true,2],[0,false,2]],false,false]
    if(op.scriptPhase)return op.scriptPhase[1]?[]:Array.from(active,id=>tokens.get(id))
    throw Error("Unexpected host operation "+raw)
  }
  const clock=vm.runInNewContext(source+"\n__newTimers()",{
    WeakRef,__rvHost:(...args)=>JSON.stringify(host(...args))
  })
  const doc=clock.scope(fn=>dispose=fn).document, el=doc.getElementById("1")
  function once(e){calls.push(e.detail)}
  el.addEventListener("notify",once,{once:true})
  assert(active.delete(1))
  el.addEventListener("notify",once,{once:true})
  assert.notEqual(tokens.get(1),tokens.get(2))
  assert.equal(Number(tokens.get(1)),Number(tokens.get(2)))
  clock.flush(clock.entries()[1])
  assert.deepEqual(retired,[1])
  assert.deepEqual([...active],[2])
  for(const detail of ["first","second"]){
    assert(el.dispatchEvent(new doc.defaultView.CustomEvent("notify",{detail})))
  }
  assert.deepEqual(calls,["first"])
  assert.deepEqual(errors,[])
  assert.equal(active.size,0)
  assert.equal(clock.snapshot(),"[[],0]")
  dispose()
}
console.log("Once retirement preserves distinct decimal Router tokens")
// A host failure during pre-activation must release the dispatch flag.
// A later failure must roll back a started choice exactly once.
for(const WeakRef of [globalThis.WeakRef,undefined]){
  for(const fault of ["choiceBegin","scriptPhase","choiceFinish"]){
    let pending=true, dispose
    const finishes=[]
    function host(name,token,raw){
      if(name==="now")return 17
      assert.equal(name,"web")
      const op=JSON.parse(raw)
      if(op.byId)return ["1"]
      if(op.eventPath)return [["1"],[[0,true,2],[0,false,2]],false,true]
      const kind=typeof op==="string"?op:Object.keys(op)[0]
      if(kind==="choiceFinish")finishes.push(op.choiceFinish)
      if(pending&&kind===fault){
        pending=false
        return {error:"injected "+fault}
      }
      if(kind==="choiceBegin")return [null,null,null]
      if(kind==="scriptPhase")return []
      if(kind==="choiceFinish")return false
      throw Error("Unexpected host operation "+raw)
    }
    const clock=vm.runInNewContext(source+"\n__newTimers()",{
      WeakRef,__rvHost:(...args)=>JSON.stringify(host(...args))
    })
    const doc=clock.scope(fn=>dispose=fn).document, el=doc.getElementById("1")
    const event=new doc.defaultView.MouseEvent("click",{bubbles:true,cancelable:true})
    assert.throws(()=>el.dispatchEvent(event),{name:"RangeError",message:"injected "+fault})
    assert.equal(event.eventPhase,0)
    assert.equal(event.currentTarget,null)
    assert.equal(event.composedPath().length,0)
    assert.equal(event.defaultPrevented,false)
    assert.deepEqual(finishes,fault==="choiceBegin"?[]:[fault==="scriptPhase"])
    assert.equal(el.dispatchEvent(event),true)
    assert.deepEqual(finishes,fault==="choiceBegin"?[false]:[fault==="scriptPhase",false])
    assert.equal(event.target,el)
    assert.equal(event.isTrusted,false)
    dispose()
    assert.equal(clock.snapshot(),"[[],0]")
  }
}
console.log("Activation failure cleanup and redispatch passed")

// Mixed scripts close the native scope even if their initial snapshot throws.
function failedMount(){
  const bridge=fs.readFileSync(require.resolve("../crates/ruvue-compiler/src/bridge.js"),"utf8")
  let cancelled=false,now=0
  const context=vm.createContext({__rvHost:(name,token,raw)=>{
    if(name==="now")return JSON.stringify(now)
    if(name==="subscription")return "1"
    const op=JSON.parse(raw)
    if(op.requestFrame)return "7"
    if(op.cancelFrame===7){cancelled=true;return "null"}
    throw Error(raw)
  }})
  vm.runInContext(bridge,context)
  const registry=fs.readFileSync(require.resolve("../crates/ruvue-backend-ruvis/src/emit/script_instances.js"),"utf8")
  context.__context=()=>({})
  vm.runInContext(registry.replace("/* @exposed */","[]").replace("/* @web */",source),context)
  const clock=vm.runInContext(source+"\n__newTimers(()=>{})",context)
  context.__rvInstall(0,()=>function(props,ctx,id,update,native){
    const scope=clock.scope(fn=>native.listeners.add(fn))
    scope.document.defaultView.requestAnimationFrame(()=>{})
    return {projection(){},snapshot(){throw Error("first snapshot failed")}}
  })
  assert.throws(()=>context.__rvMount(1,0,null,0,false),/first snapshot failed/)
  assert.equal(context.__rvLiveInstances(),"[]")
  assert(cancelled)
  assert.equal(clock.snapshot(),"[[],0]")
  // The registry creates separate native timer routes but one identity domain.
  const views=[],clocks=[]
  context.__rvInstall(1,()=>function(props,ctx,id,update,native,makeTimers){
    const local=makeTimers(()=>{})
    clocks.push(local)
    views.push(local.scope(fn=>native.listeners.add(fn)).document.defaultView)
    return {projection(){},snapshot:local.snapshot,tick:local.tick,release:()=>native.close()}
  })
  context.__rvMount(2,1,null,0,false)
  context.__rvMount(3,1,null,0,false)
  const sourceSignal=views[0].AbortSignal.timeout(20)
  now=5
  const other=new views[1].AbortController()
  const listener=()=>{}
  other.signal.addEventListener("abort",listener,{signal:sourceSignal})
  assert.equal(clocks[1].entries()[0].length,1)
  other.signal.removeEventListener("abort",listener)
  assert.equal(clocks[1].entries()[0].length,0)
  const composite=views[1].AbortSignal.any([sourceSignal])
  assert(sourceSignal instanceof views[1].AbortSignal)
  assert.equal(clocks[1].entries()[0][0][1],15)
  context.__rvReleaseInstance(2)
  let count=0
  composite.onabort=()=>count++
  context.__rvClockTick(3,clocks[1].entries()[0][0][0])
  assert.equal(count,1)
  assert.equal(sourceSignal.reason,composite.reason)
  for(const c of clocks)assert.equal(c.snapshot(),"[[],0]")
  context.__rvReleaseInstance(3)
}
failedMount()
function batch(){
  let choiceState=null
  let n=0,records=0,drains=0,delivered=0,dispose,media=false,visible=true
  const calls=[]
  const host=(name,token,raw)=>{
    if(name==="subscription")return 4
    if(name==="now")return 17
    if(name==="environment")return {hidden:!visible,focused:true}
    const op=JSON.parse(raw)
    if(op.byId)return [op.byId]
    if(op.media)return media
    if(op.scrollBy){assert.deepEqual(op.scrollBy,op.scrollBy.behavior==="smooth"?{top:10,behavior:"smooth"}:{top:0,behavior:"auto"});return true}
    if(op==="choiceState")return choiceState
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
  for(choiceState of [0,1,2,3]){
    assert.equal(canvas.checked,Boolean(choiceState&1))
    assert.equal(canvas.indeterminate,Boolean(choiceState&2))
  }
  choiceState=null
  assert(canvas.scrollBy({top:10,behavior:"smooth"}))
  assert.equal(canvas.scrollBy({top:Infinity}),true)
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
  const phases=[]
  const custom=new w.CustomEvent("Custom",{bubbles:true,cancelable:true,detail:15})
  const capture=e=>{
    assert.equal(e,custom)
    assert.equal(e.currentTarget,w)
    assert.equal(e.target,doc)
    assert.equal(e.isTrusted,false)
    assert.equal(e.composedPath()[1],w)
    assert.throws(()=>mq.dispatchEvent(e),{name:"InvalidStateError"})
    e.preventDefault()
    phases.push(e.eventPhase)
  }
  w.addEventListener("Custom",capture,{capture:true,once:true,passive:true})
  doc.addEventListener("Custom",e=>{
    phases.push(e.eventPhase,e.defaultPrevented)
    doc.addEventListener("Custom",e=>{phases.push(e.detail);e.preventDefault()},{once:true})
  },{once:true,capture:true})
  w.addEventListener("Custom",e=>phases.push(e.eventPhase),{once:true})
  assert.equal(doc.dispatchEvent(custom),false)
  assert.deepEqual(phases,[1,2,false,15,3])
  assert.equal(custom.currentTarget,null)
  assert.equal(custom.composedPath().length,0)
  assert.equal(mq.dispatchEvent(custom),false)
  assert.equal(custom.target,mq)
  assert.equal(w.dispatchEvent(new w.Event("Custom")),true)
  assert.deepEqual(phases,[1,2,false,15,3])
  // A non-bubbling document event still visits the window during capture.
  // A listener registered there is eligible at the next target phase.
  const order=[]
  w.addEventListener("phaseProbe",e=>{
    order.push(["window",e.eventPhase])
    doc.addEventListener("phaseProbe",e=>order.push(["late",e.eventPhase]),{once:true})
  },{capture:true,once:true})
  w.addEventListener("phaseProbe",()=>order.push("unexpected bubble"),{once:true})
  doc.addEventListener("phaseProbe",e=>order.push(["target",e.eventPhase]),{capture:true,once:true})
  assert.equal(doc.dispatchEvent(new w.Event("phaseProbe")),true)
  assert.deepEqual(order,[["window",1],["target",2],["late",2]])
  const local=new w.EventTarget()
  local.addEventListener("phaseProbe",e=>order.push(["local",e.eventPhase]),{once:true})
  local.dispatchEvent(new w.Event("phaseProbe",{bubbles:true}))
  assert.deepEqual(order.slice(3),[["local",2]])
  let mediaEvent,visibilityEvent
  mq.addEventListener("change",e=>{mediaEvent=e;changes++})
  w.addEventListener("visibilitychange",e=>{
    assert.equal(e.currentTarget,w)
    assert.equal(e.eventPhase,3)
    visibilityEvent=e;changes++
  },{once:true})
  visible=false;media=true
  assert.notEqual(clock.entries()[1],0)
  clock.flush(127)
  assert.equal(changes,2)
  assert(mediaEvent instanceof w.MediaQueryListEvent)
  assert.equal(mediaEvent.matches,true)
  assert.equal(mediaEvent.media,mq.media)
  assert.equal(mediaEvent.target,mq)
  assert.equal(mediaEvent.currentTarget,null)
  assert(visibilityEvent instanceof w.Event)
  assert.equal(visibilityEvent.bubbles,true)
  assert.equal(visibilityEvent.target,doc)
  assert.equal(visibilityEvent.eventPhase,0)
  assert.equal(drains,1)
  assert.equal(delivered,512)
  assert.equal(calls.length,255)
  assert(!calls.includes(3))
  dispose()
  assert.equal(canvas.getContext("2d"),null)
  assert.equal(clock.snapshot(),"[[],0]")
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
  const timer=clock.entries()[1]
  scope.clearTimeout(timer)
  await assert.rejects(clipboard.readText(),/busy/)
  result={Ok:"hello"}
  clock.flush(32)
  assert.equal(await read,"hello")
  const write=clipboard.writeText("done")
  assert.deepEqual(command,["writeText","done"])
  result={Ok:null}
  clock.flush(127)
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
  assert.equal(clock.snapshot(),"[[],0]")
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
      if(name==="now")return "17"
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
  const phases=[]
  let retained
  const observer={handleEvent(e){
    phases.push(e.eventPhase)
    if(!retained)retained=e
    else phases.push(retained===e)
  }}
  w.addEventListener("resize",observer)
  w.addEventListener("resize",observer,{once:true,capture:true})
  w.addEventListener("resize",observer,true)
  w.addEventListener("resize",()=>phases.push("middle"),{capture:true,once:true})
  const before=reads
  for(let i=0;i<1000;i++){
    assert.notEqual(clock.entries()[1],0)
    assert.equal(clock.entries()[0].length,0)
  }
  assert.equal(reads,before)
  width++
  clock.flush(127)
  assert.equal(seen,1)
  assert.deepEqual(phases,[2,"middle",2,true])
  assert.equal(retained.constructor,w.Event)
  assert.equal(retained.target,w)
  assert.equal(retained.isTrusted,true)
  assert.equal(retained.currentTarget,null)
  assert.equal(retained.composedPath().length,0)
  w.removeEventListener("resize",observer)
  const c=new w.AbortController()
  w.addEventListener("resize",()=>seen+=100,{signal:c.signal})
  c.abort("cancelled")
  assert.throws(()=>c.signal.throwIfAborted(),e=>e==="cancelled")
  w.addEventListener("resize",()=>{throw Error("test")},{once:true})
  let after=0
  w.addEventListener("resize",()=>after++)
  width++
  clock.flush(127)
  assert.equal(after,1)
  assert.equal(seen,2)
  w.removeEventListener("resize",again)
  w.addEventListener("resize",dispose)
  w.addEventListener("resize",()=>after+=10)
  width++
  clock.flush(127)
  assert.equal(after,2)
  assert.equal(clock.snapshot(),"[[],0]")
  const v=clock.scope(fn=>dispose=fn).document.defaultView
  v.requestAnimationFrame(function(){assert.equal(this,v);dispose()})
  v.requestAnimationFrame(()=>assert.fail("delivery after dispose"))
  clock.flush(127)
  assert.equal(pending.size,0)
  assert.equal(clock.snapshot(),"[[],0]")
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
  clock.flush(127)
  if(retired)assert.equal(clock.snapshot(),"[[],0]")
  observer.disconnect()
}
takeDuringFrame(true)
takeDuringFrame(false)

// Host-side counters avoid relying on assertions inside isolated user callbacks.
function webReadyContract(){
  const reports=[], active=new Set()
  let media=0, sequence=0, disposed, retired=0, calls=0, reads=0, width=20
  function host(name,token,raw){
    if(name==="reportException"){reports.push(token);return null}
    if(name==="subscription")return ++sequence
    if(name==="unsubscribe")return active.delete(+token)
    if(name==="viewport")return {logical:[width,20]}
    if(name==="now")return 17
    if(name==="environment")return {focused:true}
    if(name==="performance"){
      const [op]=JSON.parse(token)
      if(op==="observe")return ++sequence
      if(op==="disconnect"){retired++;return null}
      return []
    }
    const op=JSON.parse(raw)
    if(op.byId)return ["1"]
    if(op.subscribeScript)return subscribeScript(active,op.subscribeScript)
    if(op.media){media++;return true}
    if(op.requestFrame)return 42
    if(op.drain)return [[[42,1]],[]]
    throw Error("unexpected host request")
  }
  const clock=vm.runInNewContext(source+"\n__newTimers()",{
    __rvHost:(...args)=>JSON.stringify(host(...args))
  })
  const scope=clock.scope(fn=>disposed=fn),doc=scope.document,w=doc.defaultView
  const el=doc.getElementById("1")
  for(const [target,type] of [[el,"click"],[w,"resize"]]){
    const c=new w.AbortController()
    const added=target.addEventListener(type,()=>calls++,{
      get signal(){reads++;return c.signal},
      get once(){c.abort();return false}
    })
    assert.equal(added,undefined)
  }
  assert.equal(reads,2)
  assert.equal(active.size,0)
  const rootSignal=new w.AbortController()
  let tail=rootSignal.signal
  for(let i=0;i<10000;i++)tail=w.AbortSignal.any([tail])
  const branch=w.AbortSignal.any([rootSignal.signal])
  rootSignal.abort("chain")
  assert.equal(tail.reason,"chain")
  assert.equal(branch.reason,"chain")
  const cancelled=w.AbortSignal.any([w.AbortSignal.abort("ended")])
  assert.equal(cancelled.reason,"ended")
  const later=w.AbortSignal.timeout(5)
  clock.tick(clock.entries()[0][0][0])
  assert.equal(later.reason.name,"TimeoutError")
  assert(later.reason instanceof w.DOMException)
  assert.equal(later.reason.code,23)
  const perf=new w.PerformanceObserver(()=>{})
  perf.observe({entryTypes:["mark"]})
  Object.freeze(perf)
  for(let i=0;i<100;i++)w.matchMedia("(min-width: 10px)").addEventListener("change",()=>{})
  media=0
  w.requestAnimationFrame(()=>{throw 0})
  clock.flush(1)
  assert.equal(media,0)
  assert.equal(reports[0].trim(),"0")
  w.addEventListener("resize",()=>{throw false})
  w.addEventListener("resize",()=>calls++)
  width++
  clock.flush(8)
  assert.equal(media,1)
  assert.equal(calls,1)
  assert.equal(reports[1].trim(),"false")
  const timer=scope.setTimeout(()=>calls++,10)
  disposed()
  clock.tick(timer)
  assert.equal(retired,1)
  assert.equal(calls,1)
  assert.equal(clock.snapshot(),"[[],0]")
}
webReadyContract()

async function lifecycleContract(){
  let disposed,width=1,updates=0,aborts=0,marks=0
  const reports=[]
  const clock=vm.runInNewContext(source+"\n__newTimers()",{__rvHost(name,arg,op){
    if(name==="reportException"){reports.push(arg);return "null"}
    if(name==="viewport")return JSON.stringify({logical:[width,10]})
    if(name==="now")return 17
    if(name==="environment")return "{}"
    if(name==="performance"){
      switch(JSON.parse(arg)[0]){
        case "observe":return "1"
        case "takeRecords":return "[{}]"
        case "mark":marks++;return "{}"
      }
    }
    if(name==="native")return JSON.stringify(arg)
    if(name==="web")return JSON.parse(op).all?'["1","2"]':'["1"]'
    return "null"
  }})
  const first=clock.scope(fn=>disposed=fn).document.defaultView
  const doc=clock.scope().document,second=doc.defaultView
  const c=new second.AbortController(),signal=first.AbortSignal.any([c.signal])
  assert(signal instanceof second.AbortSignal)
  const removed=()=>aborts+=100
  signal.addEventListener("abort",removed)
  signal.removeEventListener("abort",removed)
  const order=[]
  signal.addEventListener("abort",e=>{if(e.target===signal)aborts++;order.push(1)},{once:true})
  signal.onabort=()=>{aborts++;order.push(2)}
  second.addEventListener("resize",()=>updates++,{signal})
  disposed()
  c.abort("done")
  c.abort("again")
  width++
  clock.flush(8)
  assert.equal(aborts,0)
  assert.deepEqual(order,[])
  const owner=clock.scope(fn=>disposed=fn).document.defaultView
  const upstream=owner.AbortSignal.timeout(5)
  upstream.onabort=()=>order.push("stale")
  const downstream=second.AbortSignal.any([upstream])
  downstream.onabort=()=>order.push("live")
  disposed()
  clock.tick(clock.entries()[0][0][0])
  assert.deepEqual(order,["live"])
  const during=clock.scope(fn=>disposed=fn).document.defaultView.AbortSignal.timeout(1)
  during.addEventListener("abort",()=>disposed())
  during.onabort=()=>order.push("stale")
  clock.tick(clock.entries()[0][0][0])
  assert.deepEqual(order,["live"])
  let gets=0
  second.AbortSignal.any({get [Symbol.iterator](){gets++;return function*(){}}})
  assert.equal(gets,1)
  const lifetime=clock.scope(fn=>disposed=fn).document.defaultView
  const controller=new lifetime.AbortController()
  const events=[]
  controller.signal.onabort=e=>events.push(e.isTrusted)
  controller.signal.addEventListener("extra",e=>events.push(e.type))
  controller.signal.dispatchEvent(new lifetime.Event("abort"))
  assert.equal(controller.signal.aborted,false)
  controller.abort()
  controller.signal.dispatchEvent(new lifetime.Event("abort"))
  controller.signal.dispatchEvent(new lifetime.Event("extra"))
  disposed()
  assert.equal(controller.signal.onabort,null)
  controller.signal.dispatchEvent(new lifetime.Event("extra"))
  assert.deepEqual(events,[false,true,false,"extra"])
  const late=clock.scope(fn=>disposed=fn).document.defaultView
  const deadline=late.AbortSignal.timeout(20)
  let release
  const receiver=clock.scope(fn=>release=fn).document.defaultView
  const delayed=receiver.AbortSignal.any([deadline])
  disposed()
  let observed=0
  delayed.onabort=()=>observed++
  clock.tick(clock.entries()[0][0][0])
  assert.equal(observed,1)
  assert.equal(delayed.reason.name,"TimeoutError")
  release()
  const abandoned=clock.scope(fn=>disposed=fn).document.defaultView
  const longTimer=abandoned.AbortSignal.timeout(2147483647)
  receiver.AbortSignal.any([longTimer])
  disposed()
  assert.equal(clock.snapshot(),"[[],0]")
  const retired=clock.scope(fn=>disposed=fn).document.defaultView
  const held=retired.AbortSignal.timeout(30)
  clock.scope(fn=>release=fn).document.defaultView.AbortSignal.any([held])
  disposed()
  release()
  assert.equal(clock.entries()[0].length,0)
  const a=new second.AbortController(),b=new second.AbortController()
  const any=s=>second.AbortSignal.any([s])
  const x=any(a.signal),y=any(a.signal),passive=any(a.signal)
  y.onabort=()=>order.push("y")
  x.onabort=()=>order.push("x")
  function* inputs(){yield passive;b.abort("B");a.abort("A");yield b.signal}
  assert.equal(second.AbortSignal.any(inputs()).reason,"A")
  assert.deepEqual(order,["live","x","y"])
  class Rect extends second.DOMRect {}
  const writable=new Rect()
  writable.width=7
  assert.equal(writable.width,7)
  assert(Number.isFinite(new second.DOMMatrix().rotate(1e308).a))
  {
  const makeClock=vm.runInNewContext(source+"\n__newTimers", {__rvHost(){return "0"}})
  const otherClock=makeClock()
  let release, hits=0
  const childGlobals=otherClock.scope(fn=>{release=fn}).globals
  childGlobals.globalThis.addEventListener("probe",()=>hits++)
  childGlobals.globalThis.setInterval(()=>{},50)
  childGlobals.dispatchEvent(new childGlobals.Event("probe"))
  assert.equal(hits,1)
  release()
  childGlobals.dispatchEvent(new childGlobals.Event("probe"))
  assert.equal(hits,1)
  assert.equal(otherClock.entries()[0].length,0)
  const sibling=otherClock.scope().document.defaultView
  const sibling2=makeClock().scope().document.defaultView
  assert.equal(sibling.DOMMatrix.fromMatrix(new sibling2.DOMMatrix().translate(3,4)).e,3)
  const invalid=Object.defineProperty(new second.DOMMatrix(),"m33",{value:2})
  assert.throws(()=>second.DOMMatrix.fromMatrix(invalid),/2D/)
  }
  const extended={a:2,label:"zoom"}
  assert.equal(new second.DOMMatrix().multiply(extended).a,2)
  assert.throws(()=>second.DOMMatrix.fromMatrix(Object.create({m13:2})),/Only a/)
  assert.throws(()=>second.DOMMatrix.fromMatrix(Object.defineProperty({},"m34",{value:1})),/Only a/)
  assert.throws(()=>second.DOMMatrix.fromMatrix({is2D:false}),/2D/)
  const large=new second.DOMMatrix().scale(1e308).scale(2)
  assert.equal(large.b,0)
  assert.equal(large.e,0)
  assert.throws(()=>new second.DOMMatrix([1e-310,0,0,1,0,0]).inverse(),/inverse/)
  assert.equal(updates,0)
  assert.equal(signal.reason,"done")
  const obs=new second.PerformanceObserver(async()=>{throw Error("async observation")})
  obs.observe({entryTypes:["mark"]})
  clock.flush(64)
  await new Promise(resolve=>setImmediate(resolve))
  assert.equal(reports.length,1)
  assert.match(reports[0],/async observation/)
  second.performance.mark("fits",{detail:"\u4e00".repeat(21844)})
  assert.equal(second.performance.mark("large",{detail:"\u4e00".repeat(21845)}),null)
  assert.equal(marks,1)
  const p=new second.DOMPoint(2,3)
  assert.equal(p.matrixTransform({a:2,e:4}).x,8)
  const rect=new second.DOMRectReadOnly(1,0,-2,1)
  assert.equal(Reflect.set(rect,"x",99),false)
  assert.equal(rect.left,-1)
  const list=doc.querySelectorAll("div")
  assert.deepEqual([...list.keys()],[0,1])
  assert.equal([...list.entries()][1][1],list.item(1))
  assert.equal("token" in list[0],false)
  assert.equal("token" in list[0].native,false)
  assert.equal(list[0].native.cut(),"1")
  assert.equal("watchLayout" in list[0],false)
  assert.throws(()=>new list[0].constructor("1"),/Illegal constructor/)
  console.log("Signal ownership, asynchronous errors, UTF-8 limits and geometry passed")
}
lifecycleContract().catch(e=>{console.error(e);process.exitCode=1})

async function signalRetention(){
  for(const weak of [WeakRef,undefined]){
    const clock=vm.runInNewContext(source+"\n__newTimers()",{WeakRef:weak,__rvHost:()=>"null"})
    let dispose,calls=0
    const w=clock.scope(fn=>dispose=fn).document.defaultView
    const s=w.AbortSignal.timeout(10)
    s.onabort=()=>calls++
    const sourceController=new w.AbortController(),refs=[]
    for(let i=0;i<1000;i++)refs.push(new WeakRef(w.AbortSignal.any([sourceController.signal])))
    dispose()
    assert.equal(clock.snapshot(),"[[],0]")
    clock.tick(1)
    assert.equal(calls,0)
    if(global.gc){
      for(let j=0;j<3;j++){await new Promise(resolve=>setImmediate(resolve));global.gc()}
      assert.equal(refs.filter(ref=>ref.deref()).length,0)
    }
    sourceController.abort()
    const rect=new w.DOMRect(0,0,2,2)
    rect.x="3"
    assert.equal(rect.right,5)
    const m=new w.DOMMatrix()
    m.e="2"
    assert.equal(m.e,2)
    const matrix=m.scale(2,3).rotate(90)
    const q=matrix.transformPoint({x:1})
    assert.equal(q.y,3)
    assert(Math.abs(matrix.inverse().transformPoint(q).x-1)<1e-8)
    assert.equal(matrix.toFloat32Array().length,16)
    assert.equal(matrix.toFloat64Array()[12],2)
    assert.throws(()=>matrix.scale(0).inverse(),/inverse/)
  }
}
signalRetention().catch(e=>{console.error(e);process.exitCode=1})

{
  let fill,stroke
  const clock=vm.runInNewContext(source+"\n__newTimers()",{__rvHost(name,token,raw){
    if(name==="now")return "17"
    const op=JSON.parse(raw)
    if(op.byId)return '["42"]'
    if(op.createGradient)return "0"
    if(op.setGradient){if(op.setGradient[1])stroke=op.setGradient[0];else fill=op.setGradient[0]}
    return JSON.stringify(op==="fillStyle"?fill:op==="strokeStyle"?stroke:true)
  }})
  let unmount
  const left=clock.scope(fn=>unmount=fn).document,right=clock.scope().document,w=left.defaultView
  const a=new w.AbortController(),b=new w.AbortController()
  const x=w.AbortSignal.any([a.signal]),y=w.AbortSignal.any([a.signal,b.signal])
  const order=[]
  x.onabort=()=>{order.push("x");b.abort("B")}
  y.onabort=()=>order.push("y")
  a.signal.onabort=()=>order.push("a")
  a.abort("A")
  assert.equal(y.reason,"A")
  assert.deepEqual(order,["a","x","y"])
  const first=left.getElementById("plot").getContext("2d")
  const second=right.getElementById("plot").getContext("2d")
  const g=first.createLinearGradient(0,0,1,1)
  second.strokeStyle=g;second.fillStyle=g
  assert.equal(second.fillStyle,g)
  assert.equal(second.strokeStyle,g)
  unmount()
  second.fillStyle.addColorStop(1,"#112233")
}

// Resolve the advertised paths on actual binding objects, without calling the renderer.
{
  const api=require("../docs/reference/capabilities.json").scriptHost.document
  const clock=vm.runInNewContext(source+"\n__newTimers()",{__rvHost:(name,token,raw)=>{
    const op=JSON.parse(raw)
    if(op.byId||op.all)return '["1"]'
    if(op.createGradient)return "0"
    if(op==="childCount")return "0"
    return "true"
  }})
  const scope=clock.scope(),document=scope.document,w=document.defaultView
  const el=document.getElementById("plot"),ctx=el.getContext("2d")
  assert.equal(ctx.setTransform(undefined),true)
  for(const [init,[x,y,ox,oy],expected] of require("../crates/ruvue-runtime/tests/matrix.json")){
    const m=new w.DOMMatrix(init)
    const scaled=m.scale(x,y,1,ox,oy).flipX().flipY()
    assert.deepEqual(Object.values(scaled).map(n=>n||0),expected)
    assert.equal(m.scaleSelf(x,y,1,ox,oy).multiplySelf({a:-1,d:-1}),m)
    assert.deepEqual(Object.values(m).map(n=>n||0),expected)
  }
  assert(!Object.hasOwn(api.geometry,"DOMException"))
  assert.equal(api.exceptionCodes.length,25)
  for(const [key,name,code] of api.exceptionCodes){
    assert.equal(w.DOMException[key],code)
    const e=new w.DOMException("test",name??"custom")
    assert.equal(e[key],code)
    assert.equal(e.code,name===null?0:code)
    for(const field of ["code","message","name",key]) assert.equal(Reflect.set(e,field,0),false)
  }
  assert.throws(()=>Reflect.get(w.DOMException.prototype,"name",{}),{name:"TypeError"})
  assert.throws(()=>new w.DOMException(Symbol()),{name:"TypeError"})
  const instances={NodeList:document.querySelectorAll("div"),HTMLCollection:el.children,
      CanvasGradient:ctx.createLinearGradient(0,0,10,0),AbortController:new w.AbortController()}
  if(process.argv[2]){
    const {contracts}=JSON.parse(require("node:child_process").execFileSync(
      process.argv[2],["api","--json"],{encoding:"utf8",maxBuffer:8*1024*1024}))
    const owners={Document:document,Element:el,Window:w,Clipboard:scope.navigator.clipboard,
      CanvasRenderingContext2D:ctx,Performance:w.performance,Host:scope,Tasks:scope,
      MediaQueryList:w.matchMedia("all")}
    for(const [name,record] of Object.entries(contracts)){
      if(Object.hasOwn(api.members,name))continue // checked below, including prototype and setter behavior
      const owner=name==="document"?scope:owners[record.owner]
      const key=name.split(".").pop()
      assert(owner && key in owner,"Missing JS binding "+name)
      if(["method","function","constructor"].includes(record.kind))assert.equal(typeof owner[key],"function",name)
    }
  }
  for(const [name,record] of Object.entries(api.members)){
    const [owner,key]=name.split(".")
    if(!key){assert.equal(typeof w[owner],"function",name);continue}
    if("writable" in record){
      const instance=new w[owner]()
      assert.equal(typeof instance[key],record.type,name)
      assert.equal(Reflect.set(instance,key,7),record.writable,name)
      continue
    }
    const object=record.kind.startsWith("static")?w[owner]:instances[owner]??w[owner].prototype
    assert(key in object,name)
    if(record.kind==="method"||record.kind==="static")assert.equal(typeof object[key],"function",name)
  }
  for(const key of api.canvas.methods)assert.equal(typeof ctx[key],"function",key)
  for(const key of api.canvas.state)assert(key in ctx,key)
  for(const key of api.canvasExport)assert.equal(typeof el[key],"function",key)
}
