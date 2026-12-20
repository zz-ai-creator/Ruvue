// Native clocks own deadlines. Only the script worker invokes callbacks.
function __newTimers(observe) {
    const tasks = new Map();
    // Window identity survives component boundaries. Resource ownership stays local.
    const nodes=new WeakSet();
    const frameOwners=new Map();
    const layouts=new Map(),deliveries=new Set();
    const call=(...args)=>JSON.parse(__rvHost(...args));
    const signals=new WeakMap();
    class AbortController{
        constructor(){
            const state={aborted:false,reason:undefined,callbacks:new Set()};
            const signal=Object.freeze({
                get aborted(){return state.aborted},
                get reason(){return state.reason},
                throwIfAborted(){if(state.aborted)throw state.reason}
            });
            signals.set(signal,state);
            Object.defineProperty(this,"signal",{value:signal})
        }
        abort(reason){
            const state=signals.get(this.signal);
            if(state.aborted)return;
            state.aborted=true;
            state.reason=reason===undefined?Object.assign(Error("Aborted"),{name:"AbortError"}):reason;
            for(const cancel of state.callbacks)cancel();
            state.callbacks.clear()
        }
    }
    function cancellation(options){
        if(options?.signal==null)return;
        const state=signals.get(options.signal);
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
    const intersectionEntry=(target,{rect,intersectionRect,intersectionRatio,isIntersecting})=>({target,boundingClientRect:rect,intersectionRect,intersectionRatio,isIntersecting});
    function flush(){
        let error;
        const invoke=fn=>{try{const result=fn();if(observe&&result!==undefined)observe(result)}catch(e){error??=e}};
        if(frameOwners.size||layouts.size){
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
                    if(!record){observer.unobserve(target);continue}
                    const {rect}=record;
                    if(!batches.has(observer))batches.set(observer,[]);
                    batches.get(observer).push([id,observer.kind==="resize"?{target,borderBoxSize:[{inlineSize:rect.width,blockSize:rect.height}]}:
                        intersectionEntry(target,record)]);
                }
                for(const [observer,batch] of batches){
                    const active=[];
                    for(const [id,entry] of batch){
                        const row=layouts.get(id);
                        if(row?.pending){row.pending=undefined;active.push(entry)}
                    }
                    if(active.length)invoke(()=>observer.fn(active,observer))
                }
            }
        }
        for(const fn of [...deliveries])if(deliveries.has(fn))invoke(fn);

        if(error)throw error
    }
    const tick = id => {
        if(id===0)return flush();
        const task = tasks.get(id);
        if (!task) return;
        if (!task.repeat) task.clear(id);
        const result = task.fn.call(task.view);
        if (observe) observe(result);
    };
    if (!observe) {
        globalThis.__rvClockTick = tick;
        globalThis.__rvWebReady = flush;
    }
    const entries = () => {
        const routes=Array.from(tasks, ([id,t])=>[id,t.ms,t.repeat]);
        if(frameOwners.size||layouts.size||deliveries.size)routes.push([0,null,true]);
        return routes;
    };
    return {
        tick, entries,
        snapshot: () => JSON.stringify(entries()),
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
                if (owned.delete(id)) tasks.delete(id);
            }
            if (dispose) dispose(() => {
                if(!live)return;
                for (const row of listeners.values()) detach(row);
                for(const cleanup of environmentHandlers)cleanup();
                environmentHandlers.clear();
                for(const observer of observers)observer.disconnect();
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
                    if (key !== previous) { previous = key; update(value); }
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
                let error;
                for (const notice of notices) {
                    const row = listeners.get(notice.subscription);
                    if (!row) continue;
                    if (row.once) forget(row);
                    try { const {subscription,...event}=notice; row.fn.call(row.el,Object.freeze({...event,currentTarget:row.el})); }
                    catch (e) { error ??= e; }
                }
                for (const id of retired) {
                    const row = listeners.get(id);
                    if (row) forget(row);
                }
                if (error) throw error;
            }
            function listener(el,type,fn,options,remove) {
                if(!live)return false;
                const signal=remove?undefined:cancellation(options);
                if(signal?.aborted)return false;
                let removed = false;
                const capture = typeof options === "boolean" ? options : !!options?.capture;
                for (const row of listeners.values()) {
                    if (row.el.token===el.token && row.type===type && row.fn===fn && row.capture===capture) {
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
                const once=!!options?.once, id=call("subscription");
                if (!web(el.token,{subscribe:[type,capture,once,id]}))
                    return false;
                const row={type,capture,once,el,fn,id};
                row.unlink=bindAbort(signal,()=>detach(row));
                listeners.set(id,row);
                deliveries.add(deliver);
                return true;
            }
            // Identity is scoped to a component and an instance. Engines that
            // lack weak references release retired mounts on geometric sweeps.
            const references = new Map();
            const weak = typeof WeakRef === "function";
            let sweepAt = 128;
            class NativeElement {
                constructor(token) {Object.defineProperty(this,"token",{value:token})}
            }
            for (const key of ["collection","listen","canvas","drawing","profile","motion","measure","announce","pick"]) {
                NativeElement.prototype[key] = function(value) {
                    return live ? call("native",this.token,JSON.stringify({[key]:value})) : null;
                };
            }
            for (const key of ["report","nextFrame","cut","copy","paste"]) {
                NativeElement.prototype[key] = function() {
                    return live ? call("native",this.token,JSON.stringify(key)) : null;
                };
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
            const observers=new Set();
            class Observer {
                constructor(kind,fn){
                    if(typeof fn!=="function")throw TypeError("Expected observer callback");
                    this.targets=new Map();
                    this.fn=fn;
                    this.kind=kind;
                }
                observe(target,options){
                    if(!nodes.has(target))throw TypeError("Expected a local element");
                    if(options!==undefined)throw TypeError("Observer options unsupported");
                    target=reference(target.token);
                    if(this.targets.has(target.token))return;
                    const id=web(target.token,{observe:[this.kind==="resize"?"resize":{intersection:this.thresholds},route()]});
                    if(!id)throw Error("Observation unavailable");
                    this.targets.set(target.token,id);
                    observers.add(this);
                    layouts.set(id,{target,observer:this});

                }
                unobserve(target){
                    if(!nodes.has(target))return;
                    const id=this.targets.get(target.token);
                    if(!this.targets.delete(target.token))return;
                    web(target.token,{unobserve:id});
                    layouts.delete(id);
                    if(!this.targets.size)observers.delete(this)
                }
                disconnect(){for(const id of this.targets.values())this.unobserve(layouts.get(id).target)}
            }
            class ResizeObserver extends Observer{constructor(fn){super("resize",fn)}}
            class IntersectionObserver extends Observer{
                takeRecords(){
                    const entries=[];
                    for(const id of this.targets.values()){
                        const row=layouts.get(id),target=row.target;
                        if(row.pending===null)continue;
                        const record=row.pending??web(target.token,{readObservation:id});
                        row.pending=undefined;
                        if(record)entries.push(intersectionEntry(target,record))
                    }
                    return entries
                }
                constructor(fn,options){
                super("intersection",fn);
                if(options&&Object.keys(options).some(k=>k!=="threshold"))throw TypeError("Observer options unsupported");
                const values=[].concat(options?.threshold??0);
                if(values.length>128||values.some(v=>!Number.isFinite(v)||v<0||v>1))throw RangeError("Invalid threshold");
                this.thresholds=Object.freeze((values.length?values:[0]).sort((a,b)=>a-b))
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
                    deliveries.add(readTextResult);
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
            function environmentEvents(types,read,details=()=>({})){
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
                    let error;
                    const batch=Array.from(rows,([type,set])=>[type,set,[...set]]);
                    for(const [type,set,handlers] of batch){
                        if(next[type]===before[type]||next[type]==null||before[type]==null)continue;
                        if((type==="focus"||type==="blur")&&!next[type])continue;
                        for(const [fn,row] of handlers){
                            if(!live||rows.get(type)!==set||set.get(fn)!==row)continue;
                            const {target}=row;
                            if(row.once)target.removeEventListener(type,fn);
                            try{fn.call(target,Object.freeze({type,target,currentTarget:target,...details(next)}))}
                            catch(e){error??=e}
                        }
                    }
                    if(error)throw error
                }
                return {
                    addEventListener(type,fn,options){
                        const signal=cancellation(options);
                        if(signal?.aborted)return false;
                        if(!live||!types.includes(type)||typeof fn!=="function")return false;
                        if(!rows.size){previous=read();environmentHandlers.add(cleanup);deliveries.add(deliverEnvironment);}
                        if(!rows.has(type))rows.set(type,new Map());
                        if(!rows.get(type).has(fn))rows.get(type).set(fn,{target:this,once:!!options?.once,unlink:bindAbort(signal,()=>this.removeEventListener(type,fn))});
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
                constructor(fn){
                    if(typeof fn!=="function")throw TypeError("Expected observer callback");
                    this.deliver=()=>{
                        const entries=this.takeRecords();
                        if(entries.length)fn.call(this,{
                            getEntries:()=>entries.slice(),
                            getEntriesByName:(name,type)=>entries.filter(e=>e.name===name&&(type===undefined||e.entryType===type)),
                            getEntriesByType:type=>entries.filter(e=>e.entryType===type)
                        },this)
                    }
                }
                observe(options){
                    const types=options?.entryTypes;
                    if(!Array.isArray(types)||!types.length||types.some(t=>t!=="mark"&&t!=="measure")||Object.keys(options).length!==1)throw TypeError("Expected mark or measure entryTypes");
                    const id=timing("observe",new Set(types).size===2?"both":types[0],this.id);
                    if(!id)throw Error("Performance observation unavailable");
                    this.id=String(id);
                    observers.add(this);
                    deliveries.add(this.deliver)
                }
                takeRecords(){return this.id?timing("takeRecords",this.id)??[]:[]}
                disconnect(){
                    if(this.id)timing("disconnect",this.id);
                    this.id=undefined;
                    observers.delete(this);
                    deliveries.delete(this.deliver)
                }
            }
            const performance=Object.freeze({
                now:()=>call("now"),
                get timeOrigin(){return timing("timeOrigin")},
                mark:name=>timing("mark",name),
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
                }),
                AbortController,ResizeObserver,IntersectionObserver,PerformanceObserver,requestAnimationFrame,cancelAnimationFrame,
                matchMedia(media){
                    if(typeof media!=="string")throw TypeError("Expected a media query");
                    if(web("0",{media})==null)return null;
                    const current=()=>web("0",{media});
                    return Object.freeze({media,get matches(){return current()},
                        ...environmentEvents(["change"],()=>({change:current()}),v=>({matches:v.change,media}))
                    })
                },
                performance,
                get innerWidth(){return web("0","width")},
                get innerHeight(){return web("0","height")},
                get devicePixelRatio(){return environment()?.scale ?? null}
            });
            const finite=(...args)=>args.every(n=>Number.isFinite(n)&&Number.isFinite(Math.fround(n)));
            const contexts=new WeakMap();
            class CanvasRenderingContext2D{
                constructor(canvas){Object.defineProperty(this,"canvas",{value:canvas})}
                get fillStyle(){return web(this.canvas.token,"fillStyle")}
                set fillStyle(value){this.color("fillColor",value)}
                get strokeStyle(){return web(this.canvas.token,"strokeStyle")}
                set strokeStyle(value){this.color("strokeColor",value)}
                color(key,value){
                    if(typeof value!=="string"||!/^#[0-9a-f]{6}$/i.test(value))throw TypeError("Expected #rrggbb");
                    web(this.canvas.token,{context:{[key]:[...value.slice(1).match(/../g).map(x=>parseInt(x,16)),255]}});
                }
                get lineWidth(){return web(this.canvas.token,"lineWidth")}
                set lineWidth(value){if(finite(value))web(this.canvas.token,{context:{lineWidth:value}})}
                get globalAlpha(){return web(this.canvas.token,"globalAlpha")}
                set globalAlpha(value){if(finite(value))web(this.canvas.token,{context:{alpha:value}})}
                arc(x,y,r,a,b,ccw=false){return finite(x,y,r,a,b)&&typeof ccw==="boolean"&&!!web(this.canvas.token,{context:{arc:[[x,y],r,a,b,ccw]}})}
                quadraticCurveTo(u,v,x,y){return finite(u,v,x,y)&&!!web(this.canvas.token,{context:{quadratic:[[u,v],[x,y]]}})}
                bezierCurveTo(a,b,c,d,x,y){return finite(a,b,c,d,x,y)&&!!web(this.canvas.token,{context:{cubic:[[a,b],[c,d],[x,y]]}})}
                fillText(text,x,y){return finite(x,y)&&!!web(this.canvas.token,{context:{fillText:[String(text),[x,y]]}})}
                strokeText(text,x,y){return finite(x,y)&&!!web(this.canvas.token,{context:{strokeText:[String(text),[x,y]]}})}
                reset(){return !!web(this.canvas.token,{context:"reset"})}
                resetTransform(){return !!web(this.canvas.token,{context:"resetTransform"})}
                setTransform(...m){return m.length===6&&finite(...m)&&!!web(this.canvas.token,{context:{setTransform:m}})}
                transform(...m){return m.length===6&&finite(...m)&&!!web(this.canvas.token,{context:{transform:m}})}
                setLineDash(d){return Array.isArray(d)&&d.length<=1024&&finite(...d)&&!!web(this.canvas.token,{context:{setLineDash:d}})}
                arcTo(x,y,u,v,r){return finite(x,y,u,v,r)&&!!web(this.canvas.token,{context:{arcTo:[[x,y],[u,v],r]}})}
                ellipse(x,y,u,v,t,a,b,ccw=false){return finite(x,y,u,v,t,a,b)&&typeof ccw==="boolean"&&!!web(this.canvas.token,{context:{ellipse:[[x,y],[u,v],t,a,b,ccw]}})}
                roundRect(x,y,w,h,r=0){
                    const d=Array.isArray(r)?r:[r];
                    if(!d.length||d.length>4||!finite(x,y,w,h,...d))return false;
                    const [a,b=a,c=a,f=b]=d;
                    return !!web(this.canvas.token,{context:{roundRect:[[x,y,w,h],[a,b,c,f]]}})
                }
                save(){return !!web(this.canvas.token,{context:"save"})}
                restore(){return !!web(this.canvas.token,{context:"restore"})}
                beginPath(){return !!web(this.canvas.token,{context:"begin"})}
                closePath(){return !!web(this.canvas.token,{context:"close"})}
                fill(){return !!web(this.canvas.token,{context:"fill"})}
                stroke(){return !!web(this.canvas.token,{context:"stroke"})}
                clip(){return !!web(this.canvas.token,{context:"clip"})}
                fillRect(x,y,width,height){return finite(x,y,width,height) && !!web(this.canvas.token,{context:{fillRect:[x,y,width,height]}})}
                strokeRect(x,y,width,height){return finite(x,y,width,height) && !!web(this.canvas.token,{context:{strokeRect:[x,y,width,height]}})}
                clearRect(x,y,width,height){return finite(x,y,width,height) && !!web(this.canvas.token,{context:{clearRect:[x,y,width,height]}})}
                rect(x,y,width,height){return finite(x,y,width,height) && !!web(this.canvas.token,{context:{rect:[x,y,width,height]}})}
                moveTo(x,y){return finite(x,y) && !!web(this.canvas.token,{context:{move:[x,y]}})}
                lineTo(x,y){return finite(x,y) && !!web(this.canvas.token,{context:{line:[x,y]}})}
                translate(x,y){return finite(x,y) && !!web(this.canvas.token,{context:{translate:[x,y]}})}
                scale(x,y){return finite(x,y) && !!web(this.canvas.token,{context:{scale:[x,y]}})}
                rotate(radians){return finite(radians) && !!web(this.canvas.token,{context:{rotate:radians}})}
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
                    if(!web(this.token,{context:null}))return null;
                    if(!contexts.has(this)){
                        contexts.set(this,new CanvasRenderingContext2D(this));
                    }
                    return contexts.get(this)
                }
                constructor(token) {Object.defineProperty(this,"token",{value:token,enumerable:true})}
                animate(frames,duration){
                    if(!Array.isArray(frames)||frames.length<2||frames.length>128||frames.some(k=>!k||Object.keys(k).length!==1||!Number.isFinite(k.opacity)||k.opacity<0||k.opacity>1)||
                        !Number.isInteger(duration)||duration<0||duration>4294967295)throw TypeError("Expected 2–128 opacity keyframes and unsigned duration in ms");
                    animationScope??=call("subscription");
                    const id=web(this.token,{animate:[frames,duration,animationScope]});
                    if(!id)return null;
                    const token=this.token;
                    return Object.freeze({
                        get currentTime(){return web(token,{animationTime:id})},
                        get playState(){const p=web(token,{animationPaused:id});return p==null?null:p?"paused":"running"},
                        pause:()=>!!web(this.token,{pauseAnimation:[id,true]}),
                        play:()=>!!web(this.token,{pauseAnimation:[id,false]}),
                        cancel:()=>!!web(this.token,{cancelAnimation:id})
                    });
                }
                get native(){
                    let value=nativeHandles.get(this);
                    if (!value) { value=new NativeElement(this.token); nativeHandles.set(this,value); }
                    return value;
                }
                querySelector(first){return reference(web(this.token,{first})?.[0])}
                querySelectorAll(all){return (web(this.token,{all}) || []).map(reference)}
                addEventListener(type,fn,options){return listener(this,type,fn,options,false)}
                removeEventListener(type,fn,options){return listener(this,type,fn,options,true)}
                get isConnected(){return !!web(this.token,"connected")}
                get parentElement(){return reference(web(this.token,"parent")?.[0])}
                get children(){return this._view("children")}
                get classList(){return this._view("classes")}
                _view(key){
                    let views=collections.get(this);
                    if(!views){views=Object.create(null);collections.set(this,views)}
                    return views[key]??=collection(()=>{
                        const values=web(this.token,key)||[];
                        return key==="children"?values.map(reference):values
                    },key==="classes",this.token)
                }
                get childElementCount(){return this.children.length}
                get firstElementChild(){return this.children.item(0)}
                get lastElementChild(){return reference(web(this.token,"lastChild")?.[0])}
                get previousElementSibling(){return reference(web(this.token,"previous")?.[0])}
                get nextElementSibling(){return reference(web(this.token,"next")?.[0])}
                get ownerDocument(){return document}
                isSameNode(node){return nodes.has(node)&&node.token===this.token}
                contains(node){return this.isSameNode(node) || (nodes.has(node) && !!web(this.token,{contains:node.token}))}
                get nodeType(){return 1}
                get localName(){return web(this.token,"localName")}
                get tagName(){return this.localName?.replace(/[a-z]/g,c=>c.toUpperCase()) ?? null}
                get nodeName(){return this.tagName}
                getAttribute(name){return web(this.token,{attribute:String(name)})}
                hasAttribute(name){return this.getAttribute(name)!==null}
                get id(){return this.getAttribute("id")??""}
                get className(){return this.getAttribute("class")??""}
                get checked(){return web(this.token,"checked")}
                get indeterminate(){return web(this.token,"indeterminate")}
                get required(){return !!web(this.token,"required")}
                get disabled(){return !!web(this.token,"disabled")}
                get placeholder(){return web(this.token,"placeholder")}
                get value(){return web(this.token,"value")}
                get textLength(){return web(this.token,"textLength")}
                get selectionDirection(){return web(this.token,"direction")}
                get readOnly(){return !!web(this.token,"readOnly")}
                setPointerCapture(setPointerCapture){return !!web(this.token,{setPointerCapture})}
                hasPointerCapture(hasPointerCapture){return !!web(this.token,{hasPointerCapture})}
                releasePointerCapture(releasePointerCapture){return !!web(this.token,{releasePointerCapture})}
                set scrollTop(value){this.scrollTo({top:value})}
                set scrollLeft(value){this.scrollTo({left:value})}
                get offsetWidth(){return web(this.token,"offsetWidth")}
                get offsetHeight(){return web(this.token,"offsetHeight")}
                get scrollTop(){return web(this.token,"scrollTop")}
                get scrollLeft(){return web(this.token,"scrollLeft")}
                get selectionStart(){return web(this.token,"selection")?.[0] ?? null}
                get selectionEnd(){return web(this.token,"selection")?.[1] ?? null}
                get selectedText(){return web(this.token,"selectedText")}
                matches(matches){return !!web(this.token,{matches})}
                closest(closest){return reference(web(this.token,{closest})?.[0])}
                getBoundingClientRect(){return web(this.token,"rect")}
                observeLayout(){return web(this.token,"layout")}
                watchLayout(update,ms){return watch(() => this.observeLayout(),update,ms)}
                focus(){return !!web(this.token,"focus")}
                scrollTo(x,y){return scroll(this.token,"scrollTo",x,y)}
                scrollBy(x,y){return scroll(this.token,"scrollBy",x,y)}
                scrollIntoView(){return !!web(this.token,"scrollIntoView")}
                setSelectionRange(a,b,direction="none"){return !!web(this.token,{setSelectionRange:[a,b,direction]})}
                select(){return !!web(this.token,"select")}
                insertText(insertText){return !!web(this.token,{insertText})}
                undo(){return !!web(this.token,"undo")}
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
                const element = new WebElement(token);
                nodes.add(element);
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
                    querySelectorAll: all => (web("0",{all}) || []).map(reference),
                    getElementById: byId => reference(web("0",{byId})?.[0]),
                    get activeElement(){return reference(web("0","active")?.[0])}
            };
            return {
                takeWebError: () => live ? call("takeWebError") : null,
                document,
                getComputedStyle: el => web(el.token,"style"),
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
