// Native clocks own deadlines. Only the script worker invokes callbacks.
// One identity domain per worker, separate component clocks and cleanup.
const __newTimers=(()=>{
    const nodes=new WeakMap(),paths=new WeakMap(),gradients=new WeakMap();
    const signals=new WeakMap(),controllerSignals=new WeakMap();
    /*WEB_LOCAL_PROPAGATION*/
/*WEB:exception*/
/*WEB:synthetic*/
    // Route borrowed EventTarget methods through the receiver's original
    // scope without consulting properties on the receiver or its prototype.
    const targetMethods=new WeakMap();
    function methodsOf({addEventListener,removeEventListener,dispatchEvent}){
        return {addEventListener,removeEventListener,dispatchEvent}
    }
    function targetCall(target,key,args){
        const methods=targetMethods.get(target);
        if(!methods)throw TypeError("Expected an EventTarget");
        return Reflect.apply(methods[key],target,args)
    }
    const platformRows=new Map();
/*WEB_PLATFORM*/
    // A component may mount more than once in this Worker. Subscription IDs
    // are allocated by the host, independent of component-local clocks.
    function __rvNotifyPlatform(){}
    __rvNotifyPlatform.__rvDocument=id=>platformRows.get(id)?.document;
    __rvNotifyPlatform.__rvRow=(id,event)=>platformRows.get(id)?.receive(event);
    globalThis.__rvWebEvent=(id,...payload)=>__rvCallPlatform(id,...payload);
    let abortOrder=0,signalOrder=0;
    const hex=Array.from({length:256},(_,n)=>n.toString(16).padStart(2,"0"));
/*WEB:geometry*/
    return function(observe) {
    const tasks = new Map();
    const tokenOf=node=>{if(!nodes.has(node))throw TypeError("Expected a local element");return nodes.get(node)};
    const frameOwners=new Map();
    // Setup can run before the first viewport is published. Keep these requests
    // in the component lifetime until that first presentation, without polling.
    const initialFrames=new Set();
    let initialId=0xffffffff;
    function deliverFrame(id,time){
        const row=frameOwners.get(id);
        if(!row)return;
        frameOwners.delete(id);
        row.ids.delete(id);
        invoke(()=>row.fn.call(row.view,time))
    }
    const layouts=new Map(),deliveries=new Map(),observation=new WeakMap();
    /*WEB_CONSTANTS*/
    const reachesWindow=type=>type!==documentOnlyEvent;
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
/*WEB:signals*/
    let serial=0, owner;
    const route=()=>owner??=call("subscription");
/*WEB:gradient*/
    function flush(mask){
        if((mask&VIEWPORT)&&initialFrames.size){
            const time=call("now");
            for(const id of [...initialFrames]){
                if(initialFrames.delete(id))deliverFrame(id,time)
            }
        }
        if(((mask&FRAME)&&frameOwners.size)||((mask&LAYOUT)&&layouts.size)){
            const reply=call("web","0",JSON.stringify({drain:route()}));
            if(reply){
                const [frames,records]=reply;
                for(const [id,record] of records){
                    const row=layouts.get(id);
                    if(row)row.pending=record
                }
                for(const [id,time] of frames)deliverFrame(id,time);
                const batches=new Map();
                for(const [id] of records){
                    const row=layouts.get(id);
                    if(!row||row.pending===undefined)continue;
                    const {target,observer,pending:record}=row;
                    if(!record){observation.get(observer).remove(target);continue}
                    if(!batches.has(observer))batches.set(observer,[]);
                    batches.get(observer).push([id,observation.get(observer).kind==="resize"?resizeEntry(target,record):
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
        let sources=(initialFrames.size?VIEWPORT:0)|(frameOwners.size>initialFrames.size?FRAME:0)|(layouts.size?LAYOUT:0);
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
        rootScope(){
            const host=this.scope();
            Object.assign(globalThis,host.globals);
            return host;
        },
        scope(dispose) {
            const owned = new Set();
/*WEB:abort*/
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
                for(const s of signalOwners){
                    s.orphan=true;refresh(s)
                }
                signalOwners.clear();
                signalRegistrations=new WeakMap();
                localTargets=new WeakMap();
                for(const lease of borrowed.values())lease.release();
                borrowed.clear();
                for(const id of pathIds)releasePath(id);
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
/*WEB:events*/
/*WEB:collections*/
            const environment=()=>live ? call("environment") : null;
            const observers=new Map();
/*WEB:observers*/
/*WEB:clipboard*/
            function cancelAnimationFrame(id){
                if(!live)return;
                const row=frameOwners.get(id);
                if(!row)return;
                frameOwners.delete(id);
                row.ids.delete(id);
                if(!initialFrames.delete(id))web("0",{cancelFrame:id});

            }
            function requestAnimationFrame(fn){
                if(typeof fn!=="function")throw TypeError("Expected a frame callback");
                if(!live)return null;
                let id=web("0",{requestFrame:route()});
                if(!id){
                    if(call("viewport"))return null;
                    if(initialFrames.size>=MAX_FRAMES){
                        call("frameLimit");
                        return null;
                    }
                    id=initialId--;
                    initialFrames.add(id);
                }
                frames.add(id);
                frameOwners.set(id,{ids:frames,fn,view:defaultView});

                return id
            }
/*WEB:environment*/
/*WEB:performance*/
/*WEB:window*/
            const finite=(...args)=>args.every(n=>Number.isFinite(n)&&Number.isFinite(Math.fround(n)));
/*WEB:canvas*/
/*WEB:element*/
/*WEB:document*/
            if (typeof __rvEventScopes !== "undefined") {
                // Wrappers belong to the registering scope and expire with it.
                const projection={reference,document,defaultView,reachesWindow,paths:new WeakMap()};
                __rvEventScopes.set(document,projection);
                if(!dispose)__rvEventScopes.root=projection;
            }
            const host = {
                takeWebError: () => live ? call("takeWebError") : null,
                document, Event, CustomEvent,
                ...windowFunctions,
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
            };
            // Bind methods once to the actual Window. Component scopes own their
            // listeners and deadlines even when a method is used unqualified.
            const globals={window:defaultView,self:defaultView,document};
            for(const key of Object.keys(defaultView)){
                const d=Object.getOwnPropertyDescriptor(defaultView,key);
                if(d.get)continue;
                globals[key]=["addEventListener","removeEventListener","dispatchEvent"].includes(key)
                    ? d.value.bind(defaultView) : d.value;
            }
            // A component must never register globalThis listeners on a
            // longer-lived root. Preserve access to worker primitives via prototype.
            if(dispose){
                Object.setPrototypeOf(globals,globalThis);
                globals.globalThis=globals;
            }
            host.globals=globals;
            return host;
        }
    };
}
})();
