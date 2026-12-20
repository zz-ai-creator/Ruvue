// Native clocks own deadlines. Only the script worker invokes callbacks.
function __newTimers(observe) {
    const tasks = new Map();
    // Window identity survives component boundaries. Resource ownership stays local.
    const nodes=new WeakMap();
    const tokenOf=node=>{if(!nodes.has(node))throw TypeError("Expected a local element");return nodes.get(node)};
    const frameOwners=new Map();
    const layouts=new Map(),deliveries=new Map(),observation=new WeakMap();
    /*WEB_CONSTANTS*/
    let mediaCache;
    function report(error){
        let message="Callback threw an unprintable value";
        try{message=(String(error)+" "+String(error?.stack??"")).slice(0,4096)}catch{}
        try{call("reportException",message)}catch{}
    }
    function invoke(fn){
        try{
            const result=fn();
            if(result&&typeof result.then==="function")Promise.resolve(result).catch(report);
            else if(observe&&result!==undefined)observe(result)
        }catch(e){report(e)}
    }
    const call=(...args)=>JSON.parse(__rvHost(...args));
    const signals=new WeakMap();
    // A derived signal can outlive the component that composed it.
    class AbortSignal {
        constructor(key){
            if(key!==signals)throw TypeError("Use AbortController");
            signals.set(this,{signal:this,aborted:false,reason:undefined,callbacks:new Set(),events:new Map(),onabort:null})
        }
        get aborted(){return signals.get(this).aborted}
        get reason(){return signals.get(this).reason}
        throwIfAborted(){if(this.aborted)throw this.reason}
        get onabort(){return signals.get(this).onabort}
        set onabort(fn){
            const state=signals.get(this);
            state.onabort=typeof fn==="function"?fn:null;
            if(!state.onabort)state.events.delete(null);
            else if(!state.aborted&&!state.events.has(null))state.events.set(null,{})
        }
        addEventListener(type,fn,options){
            const s=signals.get(this),source=cancellation(options);
            if(type!=="abort"||typeof fn!=="function"||s.aborted||source?.aborted||s.events.has(fn))return false;
            s.events.set(fn,{unlink:bindAbort(source,()=>this.removeEventListener(type,fn))});
            return true
        }
        removeEventListener(type,fn){
            const events=signals.get(this).events;
            if(type!=="abort"||typeof fn!=="function"||!events.has(fn))return false;
            events.get(fn).unlink?.();
            return events.delete(fn)
        }
        static abort(reason){const c=new AbortController();c.abort(reason);return c.signal}
        static timeout(ms){
            if(!Number.isInteger(ms)||ms<0||ms>2147483647)throw RangeError("Invalid timeout");
            const c=new AbortController(),id=++serial;
            const clear=()=>{tasks.delete(id);cachedTimers=cachedSnapshot=undefined};
            tasks.set(id,{ms:Math.max(1,ms),repeat:false,clear,fn:()=>c.abort(Object.assign(Error("Timed out"),{name:"TimeoutError"}))});
            cachedTimers=cachedSnapshot=undefined;
            return c.signal
        }
        static any(inputs){
            const states=Array.from(inputs,s=>{
                const state=signals.get(s);
                if(!state)throw TypeError("Expected AbortSignal");
                return state
            });
            const c=new AbortController();
            const first=states.find(s=>s.aborted);
            if(first){c.abort(first.reason);return c.signal}
            const releases=[];
            for(const s of new Set(states))releases.push(bindAbort(s,()=>{
                for(const release of releases)release();
                c.abort(s.reason)
            }));
            return c.signal
        }
    }
    let cancelling;
    class AbortController{
        constructor(){Object.defineProperty(this,"signal",{value:new AbortSignal(signals)})}
        abort(reason){
            const state=signals.get(this.signal);
            if(state.aborted)return;
            state.aborted=true;
            state.reason=reason===undefined?Object.assign(Error("Aborted"),{name:"AbortError"}):reason;
            if(cancelling){cancelling.push(state);return}
            const batch=cancelling=[state];
            try{
                for(const current of batch){
                    for(const cancel of current.callbacks){
                        try{cancel()}catch(e){report(e)}
                    }
                    current.callbacks.clear()
                }
            }finally{cancelling=undefined}
            for(const s of batch){
                const target=s.signal,event=Object.freeze({type:"abort",target,currentTarget:target});
                const handlers=[...s.events];
                for(const [fn,row] of handlers)if(s.events.get(fn)===row){
                    row.unlink?.();
                    invoke(()=>(fn??s.onabort).call(target,event))
                }
                s.events.clear()
            }
        }
    }
    function cancellation(options){
        const signal=options?.signal;
        if(signal==null)return;
        const state=signals.get(signal);
        if(!state)throw TypeError("Expected an AbortSignal from this window");
        return state
    }
    function bindAbort(state,cancel){
        if(!state)return;
        state.callbacks.add(cancel);
        return ()=>state.callbacks.delete(cancel)
    }
    let serial=0, owner;
    const route=()=>owner??=call("subscription");
    class DOMRectReadOnly{
        constructor(x=0,y=0,width=0,height=0){
            Object.defineProperties(this,Object.fromEntries(Object.entries({x,y,width,height}).map(([k,v])=>[k,{value:+v,enumerable:true,writable:new.target===DOMRect}])))
        }
        static fromRect({x,y,width,height}={}){return new this(x,y,width,height)}
        get left(){return Math.min(this.x,this.x+this.width)}
        get top(){return Math.min(this.y,this.y+this.height)}
        get right(){return Math.max(this.x,this.x+this.width)}
        get bottom(){return Math.max(this.y,this.y+this.height)}
        toJSON(){const {x,y,width,height,left,top,right,bottom}=this;return {x,y,width,height,left,top,right,bottom}}
    }
    class DOMRect extends DOMRectReadOnly{}
    class DOMPointReadOnly{
        constructor(x=0,y=0,z=0,w=1){
            Object.defineProperties(this,Object.fromEntries(Object.entries({x,y,z,w}).map(([k,v])=>[k,{value:+v,enumerable:true,writable:new.target===DOMPoint}])))
        }
        static fromPoint({x,y,z,w}={}){return new this(x,y,z,w)}
        matrixTransform(matrix={}){return DOMMatrix.fromMatrix(matrix).transformPoint(this)}
        toJSON(){const {x,y,z,w}=this;return {x,y,z,w}}
    }
    class DOMPoint extends DOMPointReadOnly{}
    class DOMMatrix{
        constructor(init=[1,0,0,1,0,0]){
            if(typeof init==="string"||init?.length!==6)throw TypeError("Expected six 2D coefficients");
            [this.a,this.b,this.c,this.d,this.e,this.f]=Array.from(init,Number)
        }
        static fromMatrix(init={}){
            if(Object.keys(init).some(k=>!["a","b","c","d","e","f"].includes(k)))throw TypeError("Only a..f are supported");
            const {a=1,b=0,c=0,d=1,e=0,f=0}=init;
            return new DOMMatrix([a,b,c,d,e,f])
        }
        get is2D(){return true}
        transformPoint({x=0,y=0,z=0,w=1}={}){
            return new DOMPoint(this.a*x+this.c*y+this.e*w,this.b*x+this.d*y+this.f*w,z,w)
        }
    }
    const rectangle=r=>r?DOMRect.fromRect(r):null;
    const intersectionEntry=(target,{rect,intersectionRect,intersectionRatio,isIntersecting,time,rootBounds})=>({
        target,time,rootBounds:rectangle(rootBounds),boundingClientRect:rectangle(rect),intersectionRect:rectangle(intersectionRect),intersectionRatio,isIntersecting
    });
    function flush(mask){
        if(((mask&FRAME)&&frameOwners.size)||((mask&LAYOUT)&&layouts.size)){
            const reply=call("web","0",JSON.stringify({drain:route()}));
            if(reply){
                const [frames,records]=reply;
                for(const [id,record] of records){
                    const row=layouts.get(id);
                    if(row)row.pending=record
                }
                for(const [id,time] of frames){
                    const row=frameOwners.get(id);
                    if(!row)continue;
                    frameOwners.delete(id);
                    row.ids.delete(id);
                    invoke(()=>row.fn.call(row.view,time))
                }
                const batches=new Map();
                for(const [id] of records){
                    const row=layouts.get(id);
                    if(!row||row.pending===undefined)continue;
                    const {target,observer,pending:record}=row;
                    if(!record){observation.get(observer).remove(target);continue}
                    const {rect}=record;
                    if(!batches.has(observer))batches.set(observer,[]);
                    batches.get(observer).push([id,observation.get(observer).kind==="resize"?{target,borderBoxSize:[{inlineSize:rect.width,blockSize:rect.height}]}:
                        intersectionEntry(target,record)]);
                }
                for(const [observer,batch] of batches){
                    const active=[];
                    for(const [id,entry] of batch){
                        const row=layouts.get(id);
                        if(row?.pending){row.pending=undefined;active.push(entry)}
                    }
                    if(active.length)invoke(()=>observation.get(observer).fn.call(observer,active,observer))
                }
            }
        }
        if(mask&VIEWPORT)mediaCache=new Map();
        try{for(const [fn,sources] of [...deliveries])if((mask&sources)&&deliveries.has(fn))invoke(fn)}
        finally{mediaCache=undefined}
    }
    const tick = id => {
        const task = tasks.get(id);
        if (!task) return;
        if (!task.repeat) task.clear(id);
        invoke(()=>task.fn.call(task.view));
    };
    if (!observe) {
        globalThis.__rvClockTick = tick;
        globalThis.__rvWebReady = flush;
    }
    let cachedTimers, cachedSnapshot, cachedSources;
    const entries = () => {
        let sources=(frameOwners.size?FRAME:0)|(layouts.size?LAYOUT:0);
        for(const mask of deliveries.values())sources|=mask;
        cachedTimers??=Array.from(tasks,([id,t])=>[id,t.ms,t.repeat]);
        return [cachedTimers,sources];
    };
    return {
        tick, entries, flush,
        snapshot(){
            const plan=entries();
            if(cachedSources!==plan[1]||!cachedSnapshot){
                cachedSources=plan[1];
                cachedSnapshot=JSON.stringify(plan)
            }
            return cachedSnapshot
        },
        scope(dispose) {
            const owned = new Set();
            const exposed=new Set();
            const clearPublic=id=>{if(exposed.has(id))clear(id)};
            function timer(fn,ms,repeat){
                const id=add(fn,ms,repeat);
                exposed.add(id);
                return id
            }
            let live = true;
            function clear(id) {
                exposed.delete(id);
                if (owned.delete(id)){tasks.delete(id);cachedTimers=cachedSnapshot=undefined}
            }
            if (dispose) dispose(() => {
                if(!live)return;
                for (const row of listeners.values()) detach(row);
                for(const cleanup of environmentHandlers)cleanup();
                environmentHandlers.clear();
                for(const release of observers.values())invoke(release);
                if(textId){deliveries.delete(readTextResult);call("cancelText",textId);rejectText(Error("Component disposed"));textId=rejectText=undefined}
                if(animationScope)web("0",{releaseAnimations:animationScope});
                for(const id of frames.keys()) cancelAnimationFrame(id);
                live = false;
                for (const id of owned) clear(id);
                keyed.clear();
                references.clear();
            });
            function add(fn, ms, repeat) {
                if (!live || typeof fn !== "function" || !Number.isInteger(ms) || ms < 1 || ms > 2147483647)
                    throw TypeError("Expected a live component, callback and positive 32-bit delay in ms");
                const id = ++serial;
                owned.add(id);
                cachedTimers=cachedSnapshot=undefined;
                tasks.set(id, { fn, ms, repeat, clear, view:defaultView });
                return id;
            }
            const send = (name, ...args) => live && call(name, ...args);
            const keyed = new Map();
            function schedule(key, fn, ms, throttle) {
                if (typeof key !== "string" || typeof fn !== "function") throw TypeError("Expected timer key and callback");
                if (throttle && keyed.has(key)) return false;
                const id = add(() => { keyed.delete(key); return fn(); }, ms, false);
                clear(keyed.get(key));
                keyed.set(key, id);
                return true;
            }
            function watch(read, update, ms) {
                if (!live || typeof read !== "function" || typeof update !== "function")
                    throw TypeError("Expected a live component and callbacks");
                let previous;
                const id = add(() => {
                    const value = read(), key = JSON.stringify(value);
                    if (key !== previous) { previous = key; return update(value); }
                }, ms, true);
                return () => clear(id);
            }
            function web(token, op) {
                const value = live ? call("web", token, JSON.stringify(op)) : null;
                if (value?.error) throw RangeError(value.error);
                return value;
            }
            const listeners = new Map();
            function forget(row) {
                row.unlink?.();
                listeners.delete(row.id);
                if (!listeners.size) {deliveries.delete(deliver);}
            }
            function detach(row) {
                call("unsubscribe",String(row.id));
                forget(row);
            }
            function deliver() {
                const [notices,retired] = call("events",JSON.stringify(Array.from(listeners.keys())));
                for (const notice of notices) {
                    const row = listeners.get(notice.subscription);
                    if (!row) continue;
                    if (row.once) forget(row);
                    const {subscription,...event}=notice;invoke(()=>row.fn.call(row.el,Object.freeze({...event,currentTarget:row.el})))
                }
                for (const id of retired) {
                    const row = listeners.get(id);
                    if (row) forget(row);
                }

            }
            function listener(el,type,fn,options,remove) {
                if(!live)return false;
                const signal=remove?undefined:cancellation(options);
                const once=!remove&&!!options?.once;
                let removed = false;
                const capture = typeof options === "boolean" ? options : !!options?.capture;
                if(!live||signal?.aborted)return false;
                for (const row of listeners.values()) {
                    if (tokenOf(row.el)===tokenOf(el) && row.type===type && row.fn===fn && row.capture===capture) {
                        if (remove) {
                            // There can be a pending once delivery and a newer
                            // registration of the same function at the same time.
                            detach(row);
                            removed = true;
                            continue;
                        }
                        if (!row.once || call("subscribed",String(row.id))) return true;
                    }
                }
                if (remove || fn==null) return removed;
                if (typeof fn!=="function") throw TypeError("Expected event callback");
                const id=call("subscription");
                if (!web(tokenOf(el),{subscribe:[type,capture,once,id]}))
                    return false;
                const row={type,capture,once,el,fn,id};
                row.unlink=bindAbort(signal,()=>detach(row));
                listeners.set(id,row);
                deliveries.set(deliver,INPUT);
                return true;
            }
            // Identity is scoped to a component and an instance. Engines that
            // lack weak references release retired mounts on geometric sweeps.
            const references = new Map();
            const weak = typeof WeakRef === "function";
            let sweepAt = 128;
            const nativeOwners=new WeakMap();
            class NativeElement {
                constructor(element){nativeOwners.set(this,element)}
            }
            for (const key of ["collection","listen","canvas","drawing","profile","motion","measure","announce","pick"]) {
                NativeElement.prototype[key] = function(value) {
                    return live ? call("native",tokenOf(nativeOwners.get(this)),JSON.stringify({[key]:value})) : null;
                };
            }
            for (const key of ["report","nextFrame","cut","copy","paste"]) {
                NativeElement.prototype[key] = function() {
                    return live ? call("native",tokenOf(nativeOwners.get(this)),JSON.stringify(key)) : null;
                };
            }
            function nodeList(ids){
                const items=(ids??[]).map(reference);
                const list={
                    get length(){return items.length},
                    item:i=>items[i>>>0]??null,
                    keys:()=>items.keys(),values:()=>items.values(),entries:()=>items.entries(),
                    forEach:(fn,receiver)=>items.forEach((v,i)=>fn.call(receiver,v,i,list)),
                    [Symbol.iterator]:()=>items.values()
                };
                items.forEach((v,i)=>Object.defineProperty(list,i,{value:v,enumerable:true}));
                return Object.freeze(list)
            }
            const collections=new WeakMap();
            const nativeHandles = new WeakMap();
            function collection(read,tokens,token) {
                const length=()=>tokens?read().length:web(token,"childCount")??0;
                const at=i=>tokens?read()[i]:reference(web(token,{childAt:i})?.[0])??undefined;
                const view={
                    get length(){return length()},
                    item(i){return at(i>>>0) ?? null},
                    [Symbol.iterator](){return read()[Symbol.iterator]()}
                };
                if(!tokens)view.namedItem=name=>reference(web(token,{namedItem:String(name)})?.[0]);
                if(tokens) Object.assign(view,{
                    contains:name=>read().includes(String(name)),
                    keys:()=>read().keys(),values:()=>read().values(),entries:()=>read().entries(),
                    forEach:(fn,arg)=>read().forEach((v,i)=>fn.call(arg,v,i,proxy))
                });
                if(tokens)Object.defineProperty(view,"value",{get:()=>read().join(" ")});
                const index=key=>typeof key==="string" && /^(0|[1-9][0-9]*)$/.test(key);
                const proxy=new Proxy(view,{
                    get:(obj,key)=>index(key)?at(Number(key)):obj[key],
                    has:(obj,key)=>index(key)?Number(key)<length():key in obj,
                    ownKeys:obj=>[...read().keys()].map(String).concat(Reflect.ownKeys(obj)),
                    getOwnPropertyDescriptor(obj,key){
                        if(!index(key))return Reflect.getOwnPropertyDescriptor(obj,key);
                        const value=at(Number(key));
                        if(value!==undefined)return {value,enumerable:true,configurable:true,writable:false}
                    },
                    set:()=>false,defineProperty:()=>false,deleteProperty:()=>false,preventExtensions:()=>false
                });
                return proxy;
            }
            const environment=()=>live ? call("environment") : null;
            const observers=new Map();
            class Observer {
                constructor(kind,fn){
                    if(typeof fn!=="function")throw TypeError("Expected observer callback");
                    const targets=new Map();
                    const remove=target=>{
                        if(!nodes.has(target))return;
                        const id=targets.get(tokenOf(target));
                        if(!targets.delete(tokenOf(target)))return;
                        layouts.delete(id);
                        if(!targets.size)observers.delete(this);
                        web(tokenOf(target),{unobserve:id})
                    };
                    const disconnect=()=>{for(const id of targets.values())remove(layouts.get(id).target)};
                    observation.set(this,{kind,fn,targets,remove,disconnect});
                }
                observe(target,options){
                    if(!nodes.has(target))throw TypeError("Expected a local element");
                    if(options!==undefined)throw TypeError("Observer options unsupported");
                    target=reference(tokenOf(target));
                    const state=observation.get(this);
                    if(state.targets.has(tokenOf(target)))return;
                    const id=web(tokenOf(target),{observe:[state.kind==="resize"?"resize":{intersection:{thresholds:this.thresholds,margin:state.margin}},route()]});
                    if(!id)throw Error("Observation unavailable");
                    state.targets.set(tokenOf(target),id);
                    observers.set(this,state.disconnect);
                    layouts.set(id,{target,observer:this});

                }
                unobserve(target){observation.get(this).remove(target)}
                disconnect(){observation.get(this).disconnect()}
            }
            class ResizeObserver extends Observer{constructor(fn){super("resize",fn)}}
            class IntersectionObserver extends Observer{
                takeRecords(){
                    const entries=[];
                    for(const id of observation.get(this).targets.values()){
                        const row=layouts.get(id),target=row.target;
                        if(row.pending===null)continue;
                        const record=row.pending??web(tokenOf(target),{readObservation:id});
                        row.pending=undefined;
                        if(record)entries.push(intersectionEntry(target,record))
                    }
                    return entries
                }
                constructor(fn,options){
                super("intersection",fn);
                if(options&&Object.keys(options).some(k=>!["root","threshold","rootMargin"].includes(k))||options?.root!=null)throw TypeError("Only the viewport root is supported");
                const parts=String(options?.rootMargin??"0px").trim().split(/\s+/);
                if(parts.length>4)throw SyntaxError("Expected up to four margins");
                const [top,right=top,bottom=top,left=right]=parts;
                const expanded=[top,right,bottom,left];
                observation.get(this).margin=expanded.map(part=>{
                    const match=/^(-?(?:\d+|\d*\.\d+))(px|%)$/.exec(part);
                    if(!match)throw SyntaxError("Expected px or %");
                    const n=Number(match[1]);
                    if(n>0||n< -1e6)throw RangeError("Only inward viewport margins up to 1000000 are supported");
                    return match[2]==="px"?{px:n}:{percent:n}
                });
                Object.defineProperties(this,{root:{value:null},rootMargin:{value:expanded.join(" ")}});
                const values=[].concat(options?.threshold??0);
                if(values.length>128||values.some(v=>!Number.isFinite(v)||v<0||v>1))throw RangeError("Invalid threshold");
                Object.defineProperty(this,"thresholds",{value:Object.freeze((values.length?values:[0]).sort((a,b)=>a-b))})
            }}
            let textId,rejectText,animationScope,readTextResult;
            function clipboardText(...args){
                return new Promise((resolve,reject)=>{
                    const id=live && call(...args);
                    if(!id)return reject(Error("Clipboard busy or unavailable"));
                    textId=id;rejectText=reject;
                    readTextResult=()=>{
                        const result=call("textResult",id);
                        if(!result)return;
                        deliveries.delete(readTextResult);readTextResult=undefined;
                        textId=rejectText=undefined;
                        if("Err" in result)reject(Error(result.Err));
                        else resolve(args[0]==="readText" ? result.Ok??"" : undefined);
                    };
                    deliveries.set(readTextResult,CLIPBOARD);
                })
            }
            const frames=new Set();
            function cancelAnimationFrame(id){
                if(!live)return;
                const row=frameOwners.get(id);
                if(!row)return;
                frameOwners.delete(id);
                row.ids.delete(id);
                web("0",{cancelFrame:id});

            }
            function requestAnimationFrame(fn){
                if(typeof fn!=="function")throw TypeError("Expected a frame callback");
                const id=web("0",{requestFrame:route()});
                if(!id)return null;
                frames.add(id);
                frameOwners.set(id,{ids:frames,fn,view:defaultView});

                return id
            }
            const environmentHandlers=new Set();
            function environmentEvents(types,read,details=()=>({}),sources=WINDOW){
                const rows=new Map();
                let previous;
                function cleanup(){
                    for(const set of rows.values())for(const row of set.values())row.unlink?.();
                    rows.clear();
                    environmentHandlers.delete(cleanup);
                    deliveries.delete(deliverEnvironment)
                }
                function deliverEnvironment(){
                    const next=read();
                    if(!live||!next)return;
                    const before=previous;previous=next;
                    if(!before)return;
                    const batch=Array.from(rows,([type,set])=>[type,set,[...set]]);
                    for(const [type,set,handlers] of batch){
                        if(next[type]===before[type]||next[type]==null||before[type]==null)continue;
                        if((type==="focus"||type==="blur")&&!next[type])continue;
                        for(const [fn,row] of handlers){
                            if(!live||rows.get(type)!==set||set.get(fn)!==row)continue;
                            const {target}=row;
                            if(row.once)target.removeEventListener(type,fn);
                            invoke(()=>fn.call(target,Object.freeze({type,target,currentTarget:target,...details(next)})))
                        }
                    }

                }
                return {
                    addEventListener(type,fn,options){
                        const signal=cancellation(options),once=!!options?.once;
                        if(signal?.aborted)return false;
                        if(!live||!types.includes(type)||typeof fn!=="function")return false;
                        if(!rows.size){previous=read();environmentHandlers.add(cleanup);deliveries.set(deliverEnvironment,sources);}
                        if(!rows.has(type))rows.set(type,new Map());
                        if(!rows.get(type).has(fn))rows.get(type).set(fn,{target:this,once,unlink:bindAbort(signal,()=>this.removeEventListener(type,fn))});
                        return true
                    },
                    removeEventListener(type,fn){
                        const set=rows.get(type);
                        if(!set?.has(fn))return false;
                        set.get(fn).unlink?.();
                        set.delete(fn);
                        if(!set.size)rows.delete(type);
                        if(!rows.size)cleanup();
                        return true
                    }
                }
            }
            const timing=(key,a,b,c)=>live?call("performance",JSON.stringify([key,a,b,c])):null;
            class PerformanceObserver{
                static get supportedEntryTypes(){return Object.freeze(["mark","measure"])}
                constructor(fn){
                    if(typeof fn!=="function")throw TypeError("Expected observer callback");
                    const state={};
                    observation.set(this,state);
                    state.take=()=>state.id?timing("takeRecords",state.id)??[]:[];
                    state.disconnect=()=>{
                        deliveries.delete(state.deliver);
                        observers.delete(this);
                        if(state.id)timing("disconnect",state.id);
                        state.id=undefined
                    };
                    state.deliver=()=>{
                        const entries=state.take();
                        if(entries.length)return fn.call(this,{
                            getEntries:()=>entries.slice(),
                            getEntriesByName:(name,type)=>entries.filter(e=>e.name===name&&(type===undefined||e.entryType===type)),
                            getEntriesByType:type=>entries.filter(e=>e.entryType===type)
                        },this)
                    }
                }
                observe(options){
                    const types=options?.entryTypes;
                    if(!Array.isArray(types)||!types.length||types.some(t=>t!=="mark"&&t!=="measure")||Object.keys(options).length!==1)throw TypeError("Expected mark or measure entryTypes");
                    const state=observation.get(this);
                    const id=timing("observe",new Set(types).size===2?"both":types[0],state.id);
                    if(!id)throw Error("Performance observation unavailable");
                    state.id=String(id);
                    observers.set(this,state.disconnect);
                    deliveries.set(state.deliver,PERFORMANCE)
                }
                takeRecords(){return observation.get(this).take()}
                disconnect(){observation.get(this).disconnect()}
            }
            const performance=Object.freeze({
                now:()=>call("now"),
                get timeOrigin(){return timing("timeOrigin")},
                mark(name,options={}){
                    if(Object.keys(options).some(k=>k!=="detail"))throw TypeError("Only mark detail is supported");
                    const detail=JSON.stringify(options.detail??null);
                    if(detail===undefined)throw TypeError("Expected JSON detail");
                    let bytes=0;
                    for(const ch of detail){
                        const n=ch.codePointAt(0);
                        bytes+=n<128?1:n<2048?2:n<65536?3:4;
                        if(bytes>MAX_DETAIL)return null
                    }
                    return timing("mark",name,detail)
                },
                measure:(name,start,end)=>timing("measure",name,start,end),
                getEntries:()=>timing("getEntries")??[],
                getEntriesByType:type=>timing("getEntriesByType",type)??[],
                getEntriesByName:(name,type)=>timing("getEntriesByName",name,type)??[],
                clearMarks(name){timing("clearMarks",name)},
                clearMeasures(name){timing("clearMeasures",name)}
            });
            const defaultView=Object.freeze({
                ...environmentEvents(["resize","focus","blur"],()=>{
                    const v=call("viewport"),focused=environment()?.focused;
                    return {resize:v?.logical.join(","),focus:focused,blur:focused==null?null:!focused}
                },undefined,VIEWPORT|WINDOW),
                DOMRect,DOMRectReadOnly,DOMPoint,DOMPointReadOnly,DOMMatrix,AbortSignal,AbortController,ResizeObserver,IntersectionObserver,PerformanceObserver,requestAnimationFrame,cancelAnimationFrame,
                matchMedia(media){
                    if(typeof media!=="string")throw TypeError("Expected a media query");
                    if(web("0",{media})==null)return null;
                    const current=()=>{
                        if(!mediaCache)return web("0",{media});
                        if(!mediaCache.has(media))mediaCache.set(media,web("0",{media}));
                        return mediaCache.get(media)
                    };
                    return Object.freeze({media,get matches(){return current()},
                        ...environmentEvents(["change"],()=>({change:current()}),v=>({matches:v.change,media}),VIEWPORT)
                    })
                },
                performance,
                get innerWidth(){return web("0","width")},
                get innerHeight(){return web("0","height")},
                get devicePixelRatio(){return environment()?.scale ?? null}
            });
            const finite=(...args)=>args.every(n=>Number.isFinite(n)&&Number.isFinite(Math.fround(n)));
            const contexts=new WeakMap();
            const hex=Array.from({length:256},(_,n)=>n.toString(16).padStart(2,"0"));
            const integer=n=>Number.isInteger(n)&&n>=-2147483648&&n<=2147483647;
            function imageData(w,h,data){
                if(!integer(w)||!integer(h)||w<=0||h<=0||w*h>MAX_PIXELS)return null;
                const bytes=new Uint8ClampedArray(w*h*4);
                if(data)for(let i=0;i<bytes.length;i++)bytes[i]=parseInt(data.slice(i*2,i*2+2),16);
                return Object.freeze({width:w,height:h,data:bytes})
            }
            class CanvasRenderingContext2D{
                constructor(canvas){Object.defineProperty(this,"canvas",{value:canvas})}
                getTransform(){
                    const m=web(tokenOf(this.canvas),"getTransform");
                    if(!m)return null;
                    return new DOMMatrix(m)
                }
                measureText(text){return web(tokenOf(this.canvas),{measureText:String(text)})}
                isPointInPath(x,y,rule="nonzero"){
                    if(!["nonzero","evenodd"].includes(rule))throw TypeError("Invalid fill rule");
                    return finite(x,y)&&!!web(tokenOf(this.canvas),{isPointInPath:[[x,y],rule==="evenodd"]})
                }
                isPointInStroke(x,y){return finite(x,y)&&!!web(tokenOf(this.canvas),{isPointInStroke:[x,y]})}
                getLineDash(){return web(tokenOf(this.canvas),"getLineDash")}
                get lineCap(){return web(tokenOf(this.canvas),"lineCap")}
                set lineCap(v){if(["butt","round","square"].includes(v))web(tokenOf(this.canvas),{setLineCap:v})}
                get lineJoin(){return web(tokenOf(this.canvas),"lineJoin")}
                set lineJoin(v){if(["miter","round","bevel"].includes(v))web(tokenOf(this.canvas),{setLineJoin:v})}
                get globalCompositeOperation(){return web(tokenOf(this.canvas),"globalCompositeOperation")}
                set globalCompositeOperation(v){if(["source-over","multiply","screen","darken","lighten","difference","exclusion"].includes(v))web(tokenOf(this.canvas),{setGlobalCompositeOperation:v})}
                get imageSmoothingEnabled(){return web(tokenOf(this.canvas),"imageSmoothingEnabled")}
                set imageSmoothingEnabled(v){if(typeof v==="boolean")web(tokenOf(this.canvas),{setImageSmoothingEnabled:v})}
                get miterLimit(){return web(tokenOf(this.canvas),"miterLimit")}
                set miterLimit(v){if(finite(v))web(tokenOf(this.canvas),{setMiterLimit:v})}
                get shadowBlur(){return web(tokenOf(this.canvas),"shadowBlur")}
                set shadowBlur(v){if(finite(v))web(tokenOf(this.canvas),{setShadowBlur:v})}
                get shadowOffsetX(){return web(tokenOf(this.canvas),"shadowOffsetX")}
                set shadowOffsetX(v){if(finite(v))web(tokenOf(this.canvas),{setShadowOffsetX:v})}
                get shadowOffsetY(){return web(tokenOf(this.canvas),"shadowOffsetY")}
                set shadowOffsetY(v){if(finite(v))web(tokenOf(this.canvas),{setShadowOffsetY:v})}
                get shadowColor(){
                    const c=web(tokenOf(this.canvas),"shadowColor");
                    return c?"#"+c.slice(0,c[3]===255?3:4).map(x=>hex[x]).join(""):null
                }
                set shadowColor(v){
                    if(typeof v==="string"&&/^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(v))
                        web(tokenOf(this.canvas),{setShadowColor:v.slice(1).padEnd(8,"f").match(/../g).map(x=>parseInt(x,16))})
                }
                get lineDashOffset(){return web(tokenOf(this.canvas),"lineDashOffset")}
                set lineDashOffset(offset){if(finite(offset))web(tokenOf(this.canvas),{setLineDashOffset:offset})}
                createImageData(w,h){return live?imageData(Math.abs(w),Math.abs(h)):null}
                getImageData(x,y,w,h){
                    if(![x,y,w,h].every(integer)||!w||!h||Math.abs(w*h)>MAX_PIXELS)return null;
                    if(w<0){x+=w;w=-w}if(h<0){y+=h;h=-h}
                    if(!integer(x)||!integer(y))return null;
                    const result=web(tokenOf(this.canvas),{getImageData:[[x,y],[w,h]]});
                    return result?imageData(w,h,result.data):null
                }
                putImageData(image,x,y){
                    const {width,height,data}=image;
                    if(![width,height,x,y].every(integer)||width<=0||height<=0||width*height>MAX_PIXELS||
                        !(data instanceof Uint8ClampedArray)||data.length!==width*height*4)return false;
                    let packed="";
                    for(let i=0;i<data.length;i++)packed+=hex[data[i]];
                    return !!web(tokenOf(this.canvas),{putImageData:[{width,height,data:packed},[x,y]]})
                }
                drawImage(source,...args){
                    if(!nodes.has(source)||![2,4,8].includes(args.length)||!finite(...args))return false;
                    const crop=args.length===8?args.splice(0,4):null;
                    return !!web(tokenOf(this.canvas),{drawImage:[tokenOf(source),crop,args.slice(0,2),args.length===4?args.slice(2):null]})
                }
                get fillStyle(){return web(tokenOf(this.canvas),"fillStyle")}
                set fillStyle(value){this.#color("fillColor",value)}
                get strokeStyle(){return web(tokenOf(this.canvas),"strokeStyle")}
                set strokeStyle(value){this.#color("strokeColor",value)}
                #color(key,value){
                    if(typeof value!=="string"||!/^#[0-9a-f]{6}$/i.test(value))throw TypeError("Expected #rrggbb");
                    web(tokenOf(this.canvas),{context:{[key]:[...value.slice(1).match(/../g).map(x=>parseInt(x,16)),255]}});
                }
                get lineWidth(){return web(tokenOf(this.canvas),"lineWidth")}
                set lineWidth(value){if(finite(value))web(tokenOf(this.canvas),{context:{lineWidth:value}})}
                get globalAlpha(){return web(tokenOf(this.canvas),"globalAlpha")}
                set globalAlpha(value){if(finite(value))web(tokenOf(this.canvas),{context:{alpha:value}})}
                arc(x,y,r,a,b,ccw=false){return finite(x,y,r,a,b)&&typeof ccw==="boolean"&&!!web(tokenOf(this.canvas),{context:{arc:[[x,y],r,a,b,ccw]}})}
                quadraticCurveTo(u,v,x,y){return finite(u,v,x,y)&&!!web(tokenOf(this.canvas),{context:{quadratic:[[u,v],[x,y]]}})}
                bezierCurveTo(a,b,c,d,x,y){return finite(a,b,c,d,x,y)&&!!web(tokenOf(this.canvas),{context:{cubic:[[a,b],[c,d],[x,y]]}})}
                fillText(text,x,y){return finite(x,y)&&!!web(tokenOf(this.canvas),{context:{fillText:[String(text),[x,y]]}})}
                strokeText(text,x,y){return finite(x,y)&&!!web(tokenOf(this.canvas),{context:{strokeText:[String(text),[x,y]]}})}
                reset(){return !!web(tokenOf(this.canvas),{context:"reset"})}
                resetTransform(){return !!web(tokenOf(this.canvas),{context:"resetTransform"})}
                setTransform(...m){return m.length===6&&finite(...m)&&!!web(tokenOf(this.canvas),{context:{setTransform:m}})}
                transform(...m){return m.length===6&&finite(...m)&&!!web(tokenOf(this.canvas),{context:{transform:m}})}
                setLineDash(d){return Array.isArray(d)&&d.length<=MAX_DASH&&finite(...d)&&!!web(tokenOf(this.canvas),{context:{setLineDash:d}})}
                arcTo(x,y,u,v,r){return finite(x,y,u,v,r)&&!!web(tokenOf(this.canvas),{context:{arcTo:[[x,y],[u,v],r]}})}
                ellipse(x,y,u,v,t,a,b,ccw=false){return finite(x,y,u,v,t,a,b)&&typeof ccw==="boolean"&&!!web(tokenOf(this.canvas),{context:{ellipse:[[x,y],[u,v],t,a,b,ccw]}})}
                roundRect(x,y,w,h,r=0){
                    const d=Array.isArray(r)?r:[r];
                    if(!d.length||d.length>4||!finite(x,y,w,h,...d))return false;
                    const [a,b=a,c=a,f=b]=d;
                    return !!web(tokenOf(this.canvas),{context:{roundRect:[[x,y,w,h],[a,b,c,f]]}})
                }
                save(){return !!web(tokenOf(this.canvas),{context:"save"})}
                restore(){return !!web(tokenOf(this.canvas),{context:"restore"})}
                beginPath(){return !!web(tokenOf(this.canvas),{context:"begin"})}
                closePath(){return !!web(tokenOf(this.canvas),{context:"close"})}
                fill(rule="nonzero"){
                    if(!["nonzero","evenodd"].includes(rule))throw TypeError("Invalid fill rule");
                    return !!web(tokenOf(this.canvas),{context:rule==="evenodd"?"fillEvenOdd":"fill"})
                }
                stroke(){return !!web(tokenOf(this.canvas),{context:"stroke"})}
                clip(rule="nonzero"){
                    if(!["nonzero","evenodd"].includes(rule))throw TypeError("Invalid fill rule");
                    return !!web(tokenOf(this.canvas),{context:rule==="evenodd"?"clipEvenOdd":"clip"})
                }
                fillRect(x,y,width,height){return finite(x,y,width,height) && !!web(tokenOf(this.canvas),{context:{fillRect:[x,y,width,height]}})}
                strokeRect(x,y,width,height){return finite(x,y,width,height) && !!web(tokenOf(this.canvas),{context:{strokeRect:[x,y,width,height]}})}
                clearRect(x,y,width,height){return finite(x,y,width,height) && !!web(tokenOf(this.canvas),{context:{clearRect:[x,y,width,height]}})}
                rect(x,y,width,height){return finite(x,y,width,height) && !!web(tokenOf(this.canvas),{context:{rect:[x,y,width,height]}})}
                moveTo(x,y){return finite(x,y) && !!web(tokenOf(this.canvas),{context:{move:[x,y]}})}
                lineTo(x,y){return finite(x,y) && !!web(tokenOf(this.canvas),{context:{line:[x,y]}})}
                translate(x,y){return finite(x,y) && !!web(tokenOf(this.canvas),{context:{translate:[x,y]}})}
                scale(x,y){return finite(x,y) && !!web(tokenOf(this.canvas),{context:{scale:[x,y]}})}
                rotate(radians){return finite(radians) && !!web(tokenOf(this.canvas),{context:{rotate:radians}})}
            }
            function scroll(token,key,x,y){
                const options=typeof x==="object"&&x!==null?x:{left:x,top:y};
                const {left,top,behavior="auto"}=options;
                if((left!==undefined&&!Number.isFinite(left))||(top!==undefined&&!Number.isFinite(top))||
                   !["instant","auto","smooth"].includes(behavior))return false;
                return !!web(token,{[key]:{left,top,behavior}})
            }
            class WebElement {
                getContext(type){
                    if(type!=="2d")return null;
                    if(!web(tokenOf(this),{context:null}))return null;
                    if(!contexts.has(this)){
                        contexts.set(this,new CanvasRenderingContext2D(this));
                    }
                    return contexts.get(this)
                }
                constructor(key,token){if(key!==nodes)throw TypeError("Illegal constructor");nodes.set(this,token)}
                animate(frames,duration){
                    if(!Array.isArray(frames)||frames.length<2||frames.length>128||frames.some(k=>!k||Object.keys(k).length!==1||!Number.isFinite(k.opacity)||k.opacity<0||k.opacity>1)||
                        !Number.isInteger(duration)||duration<0||duration>4294967295)throw TypeError("Expected 2–128 opacity keyframes and unsigned duration in ms");
                    animationScope??=call("subscription");
                    const id=web(tokenOf(this),{animate:[frames,duration,animationScope]});
                    if(!id)return null;
                    const token=tokenOf(this);
                    return Object.freeze({
                        get currentTime(){return web(token,{animationTime:id})},
                        get playState(){const p=web(token,{animationPaused:id});return p==null?null:p?"paused":"running"},
                        pause:()=>!!web(tokenOf(this),{pauseAnimation:[id,true]}),
                        play:()=>!!web(tokenOf(this),{pauseAnimation:[id,false]}),
                        cancel:()=>!!web(tokenOf(this),{cancelAnimation:id})
                    });
                }
                get native(){
                    let value=nativeHandles.get(this);
                    if (!value) { value=new NativeElement(this); nativeHandles.set(this,value); }
                    return value;
                }
                querySelector(first){return reference(web(tokenOf(this),{first})?.[0])}
                querySelectorAll(all){return nodeList(web(tokenOf(this),{all}))}
                addEventListener(type,fn,options){return listener(this,type,fn,options,false)}
                removeEventListener(type,fn,options){return listener(this,type,fn,options,true)}
                get isConnected(){return !!web(tokenOf(this),"connected")}
                get parentElement(){return reference(web(tokenOf(this),"parent")?.[0])}
                get children(){return this.#view("children")}
                get classList(){return this.#view("classes")}
                #view(key){
                    let views=collections.get(this);
                    if(!views){views=Object.create(null);collections.set(this,views)}
                    return views[key]??=collection(()=>{
                        const values=web(tokenOf(this),key)||[];
                        return key==="children"?values.map(reference):values
                    },key==="classes",tokenOf(this))
                }
                get childElementCount(){return this.children.length}
                get firstElementChild(){return this.children.item(0)}
                get lastElementChild(){return reference(web(tokenOf(this),"lastChild")?.[0])}
                get previousElementSibling(){return reference(web(tokenOf(this),"previous")?.[0])}
                get nextElementSibling(){return reference(web(tokenOf(this),"next")?.[0])}
                get ownerDocument(){return document}
                isSameNode(node){return nodes.has(node)&&tokenOf(node)===tokenOf(this)}
                contains(node){return this.isSameNode(node) || (nodes.has(node) && !!web(tokenOf(this),{contains:tokenOf(node)}))}
                get nodeType(){return 1}
                get localName(){return web(tokenOf(this),"localName")}
                get tagName(){return this.localName?.replace(/[a-z]/g,c=>c.toUpperCase()) ?? null}
                get nodeName(){return this.tagName}
                getAttribute(name){return web(tokenOf(this),{attribute:String(name)})}
                hasAttribute(name){return this.getAttribute(name)!==null}
                get id(){return this.getAttribute("id")??""}
                get className(){return this.getAttribute("class")??""}
                get checked(){return web(tokenOf(this),"checked")}
                get indeterminate(){return web(tokenOf(this),"indeterminate")}
                get required(){return !!web(tokenOf(this),"required")}
                get disabled(){return !!web(tokenOf(this),"disabled")}
                get placeholder(){return web(tokenOf(this),"placeholder")}
                get value(){return web(tokenOf(this),"value")}
                get textLength(){return web(tokenOf(this),"textLength")}
                get selectionDirection(){return web(tokenOf(this),"direction")}
                get readOnly(){return !!web(tokenOf(this),"readOnly")}
                setPointerCapture(setPointerCapture){return !!web(tokenOf(this),{setPointerCapture})}
                hasPointerCapture(hasPointerCapture){return !!web(tokenOf(this),{hasPointerCapture})}
                releasePointerCapture(releasePointerCapture){return !!web(tokenOf(this),{releasePointerCapture})}
                set scrollTop(value){this.scrollTo({top:value})}
                set scrollLeft(value){this.scrollTo({left:value})}
                get offsetWidth(){return web(tokenOf(this),"offsetWidth")}
                get offsetHeight(){return web(tokenOf(this),"offsetHeight")}
                get scrollTop(){return web(tokenOf(this),"scrollTop")}
                get scrollLeft(){return web(tokenOf(this),"scrollLeft")}
                get selectionStart(){return web(tokenOf(this),"selection")?.[0] ?? null}
                get selectionEnd(){return web(tokenOf(this),"selection")?.[1] ?? null}
                get selectedText(){return web(tokenOf(this),"selectedText")}
                matches(matches){return !!web(tokenOf(this),{matches})}
                closest(closest){return reference(web(tokenOf(this),{closest})?.[0])}
                getBoundingClientRect(){return rectangle(web(tokenOf(this),"rect"))}
                focus(){return !!web(tokenOf(this),"focus")}
                scrollTo(x,y){return scroll(tokenOf(this),"scrollTo",x,y)}
                scrollBy(x,y){return scroll(tokenOf(this),"scrollBy",x,y)}
                scrollIntoView(options={}){
                    if(typeof options==="boolean")options={block:options?"start":"end"};
                    if(!options||typeof options!=="object"||Object.keys(options).some(k=>!["block","inline","behavior"].includes(k)))throw TypeError("Invalid scroll options");
                    const {block="start",inline="nearest",behavior="auto"}=options;
                    if(![block,inline].every(v=>["start","center","end","nearest"].includes(v))||!["auto","instant","smooth"].includes(behavior))throw TypeError("Invalid scroll alignment");
                    return !!web(tokenOf(this),{scrollIntoView:{block,inline,behavior}})
                }
                setSelectionRange(a,b,direction="none"){return !!web(tokenOf(this),{setSelectionRange:[a,b,direction]})}
                select(){return !!web(tokenOf(this),"select")}
                insertText(insertText){return !!web(tokenOf(this),{insertText})}
                undo(){return !!web(tokenOf(this),"undo")}
            }
            function reference(token) {
                if (!token) return null;
                const cached = references.get(token);
                if (cached) {
                    const previous = weak ? cached.deref() : cached;
                    if (previous) return previous;
                }
                if (references.size >= sweepAt) {
                    if (weak) {
                        for (const [key,ref] of references) if (!ref.deref()) references.delete(key);
                    } else {
                        const stale = web("0",{disconnected:Array.from(references.keys())});
                        for (const key of stale || []) references.delete(key);
                    }
                    sweepAt = Math.max(128,references.size*2);
                }
                const element = new WebElement(nodes,token);
                references.set(token,weak ? new WeakRef(element) : element);
                return element;
            }
            const document={
                    defaultView,
                    ...environmentEvents(["visibilitychange"],()=>({visibilitychange:document.hidden})),
                    hasFocus:()=>environment()?.focused ?? null,
                    get hidden(){return environment()?.hidden??null},
                    get visibilityState(){const h=this.hidden;return h==null?null:h?"hidden":"visible"},
                    querySelector: first => reference(web("0",{first})?.[0]),
                    querySelectorAll: all => nodeList(web("0",{all})),
                    getElementById: byId => reference(web("0",{byId})?.[0]),
                    get activeElement(){return reference(web("0","active")?.[0])}
            };
            return {
                takeWebError: () => live ? call("takeWebError") : null,
                document,
                getComputedStyle: el => web(tokenOf(el),"style"),
                watchHost: watch,
                takeResult: ticket => live ? call("takeResult", ticket) : null,
                get platform(){return call("env").platform}, get arch(){return call("env").arch},
                get family(){return call("env").family}, get debug(){return call("env").debug},
                windowInfo: () => live ? call("windowInfo") : null,
                windowState:()=>live?call("windowState"):null,
                queryWindow: () => send("queryWindow"),
                requestClose: () => send("requestClose"),
                resolveClose: (id,allow) => send("resolveClose",id,allow),
                guardClose: guard => send("guardClose",guard),
                openWindow: options => live ? call("openWindow",JSON.stringify(options)) : null,
                takeWindowEvents: () => live ? call("takeWindowEvents") : [],
                postWindow: (id,text) => send("postWindow",id,text),
                currentWindow: op => send("window", JSON.stringify(op)),
                navigator:Object.freeze({clipboard:Object.freeze({
                    readText:()=>clipboardText("readText"),
                    writeText:text=>clipboardText("writeText",String(text))
                })}),
                viewport: () => live ? call("viewport") : null,
                debounce: (key,fn,ms) => schedule(key,fn,ms,false),
                throttle: (key,fn,ms) => schedule(key,fn,ms,true),
                cancel: key => { if (typeof key==="string") {clear(keyed.get(key)); keyed.delete(key);} else clearPublic(key); },
                setTimeout: (fn, ms) => timer(fn, ms, false),
                setInterval: (fn, ms) => timer(fn, ms, true),
                clearTimeout: clearPublic,
                clearInterval: clearPublic
            };
        }
    };
}
