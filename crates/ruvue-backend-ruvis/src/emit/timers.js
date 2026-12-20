// Native clocks own deadlines. Only the script worker invokes callbacks.
function __newTimers(observe) {
    const afterFrame = new Set();
    globalThis.__rvAfterFrame = () => {
        const batch=Array.from(afterFrame);
        for(const entry of batch){
            if(!afterFrame.delete(entry)) continue;
            entry.release();
            const result=entry.fn();
            if(observe) observe(result);
        }
    };
    const intersections = new Map();
    const rect = ([x,y,width,height]) => Object.freeze({x,y,width,height,left:x,top:y,right:x+width,bottom:y+height});
    globalThis.__rvIntersect = id => {
        const watcher=intersections.get(id);
        if(!watcher) return;
        const entries=watcher.takeRecords();
        if(entries.length){
            const result=watcher.callback(entries,watcher);
            if(observe) observe(result);
        }
    };
    const observers = new Map();
    const size = (w,h) => Object.freeze([Object.freeze({inlineSize:w,blockSize:h})]);
    globalThis.__rvResize = id => {
        const watcher = observers.get(id);
        if (!watcher) return;
        const entries = [];
        const [samples,removed]=JSON.parse(__rvHost("takeSizes",id));
        for (const [token,b] of samples) {
            const target=watcher.targets.get(token);
            if (!target) continue;
            const [x,y,width,height]=b.contentRect;
            entries.push(Object.freeze({
                target,
                contentRect:Object.freeze({x,y,width,height,left:x,top:y,right:x+width,bottom:y+height}),
                contentBoxSize:size(width,height), borderBoxSize:size(...b.borderSize),
                devicePixelContentBoxSize:size(...b.deviceContentSize)
            }));
        }
        for (const token of removed) watcher.targets.delete(token);
        if (!watcher.targets.size) watcher.disconnect();
        if(entries.length){
            const result=watcher.callback(entries,watcher);
            if(observe) observe(result);
        }
    };
    const tasks = new Map();
    let serial = 0;
    const tick = id => {
        const task = tasks.get(id);
        if (!task) return;
        if (!task.repeat) task.clear(id);
        const result = task.fn();
        if (observe) observe(result);
    };
    if (!observe) globalThis.__rvClockTick = tick;
    const entries = () => Array.from(tasks, ([id, t]) => [id, t.ms, t.repeat]);
    return {
        tick, entries,
        snapshot: () => JSON.stringify(entries()),
        scope(dispose) {
            const owned = new Set();
            const frames = new Set();
            let live = true;
            function clear(id) {
                if (owned.delete(id)) tasks.delete(id);
            }
            if (dispose) dispose(() => {
                live = false;
                for(const entry of frames) entry.release();
                for (const id of owned) clear(id);
                keyed.clear();
            });
            function add(fn, ms, repeat) {
                if (!live || typeof fn !== "function" || !Number.isInteger(ms) || ms < 1 || ms > 2147483647)
                    throw TypeError("Expected a live component, callback and positive 32-bit delay in ms");
                const id = ++serial;
                owned.add(id);
                tasks.set(id, { fn, ms, repeat, clear });
                return id;
            }
            const call = (...args) => JSON.parse(__rvHost(...args));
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
            const watchers = new Set();
            if (dispose) dispose(() => {
                for (const observer of watchers) observer.disconnect();
            });
            const ownedIntersections=new Set();
            if(dispose) dispose(()=>{for(const watcher of ownedIntersections) watcher.release("dispose")});
            class IntersectionObserver {
                constructor(callback, options={}) {
                    if(typeof callback!=="function") throw TypeError("Expected intersection callback");
                    const {root=null,rootMargin="0px",threshold=0}=options;
                    if(root!==null && typeof root.token!=="string") throw TypeError("Expected root element");
                    if(options.trackVisibility || options.delay || options.scrollMargin!==undefined)
                        throw TypeError("Visibility, delay and scrollMargin are unavailable");
                    const parts=String(rootMargin).trim().split(/\s+/);
                    if(parts.length>4 || parts.some(v=>!/^[-+]?(?:\d*\.)?\d+(?:[eE][-+]?\d+)?(?:px|%)$/.test(v)))
                        throw SyntaxError("Expected one to four px or % margins");
                    const [a,b=a,c=a,d=b]=parts;
                    const thresholds=Array.isArray(threshold)?threshold.map(Number):[Number(threshold)];
                    if(!thresholds.length) thresholds.push(0);
                    if(thresholds.some(t=>!(t>=0 && t<=1))) throw RangeError("Threshold outside [0,1]");
                    this.callback=callback;
                    this.targets=new Map();
                    this.active=new Set();
                    this.id="";
                    Object.defineProperties(this,{
                        root:{value:root},rootMargin:{value:[a,b,c,d].join(" ")},
                        thresholds:{value:Object.freeze(thresholds.sort((x,y)=>x-y))}
                    });
                }
                observe(target){
                    if(!live || !target || typeof target.token!=="string") throw TypeError("Expected live element");
                    if(this.active.has(target.token)) return;
                    const options=JSON.stringify({root:this.root?.token,margin:this.rootMargin,thresholds:this.thresholds});
                    const id=call("observeIntersection",this.id,target.token,options);
                    if(!id) throw Error("IntersectionObserver requires intersection-geometry 1 and mounted elements");
                    this.id=id;
                    this.targets.set(target.token,target);
                    this.active.add(target.token);
                    ownedIntersections.add(this);
                    intersections.set(id,this);
                }
                release(token){
                    if(!this.id || call("releaseIntersection",this.id,token)) return;
                    intersections.delete(this.id);
                    ownedIntersections.delete(this);
                    this.id="";
                    this.targets.clear();
                    this.active.clear();
                }
                unobserve(target){if(this.active.delete(target.token)) this.release(target.token)}
                disconnect(){this.active.clear();this.release("")}
                takeRecords(){
                    if(!this.id) return [];
                    const [samples,removed]=call("takeIntersections",this.id);
                    const entries=samples.map(([token,b])=>Object.freeze({...b,target:this.targets.get(token),
                        rootBounds:rect(b.rootBounds),intersectionRect:rect(b.intersectionRect),
                        boundingClientRect:rect(b.boundingClientRect)}));
                    for(const token of removed) this.active.delete(token);
                    for(const token of this.targets.keys()) if(!this.active.has(token)) this.targets.delete(token);
                    if(!this.active.size) this.release("");
                    return entries;
                }
            }
            class ResizeObserver {
                constructor(callback) {
                    if (typeof callback !== "function") throw TypeError("Expected resize callback");
                    this.callback = callback;
                    this.targets = new Map();
                    this.id = "";
                }
                observe(target, options = {}) {
                    const box = options.box ?? "content-box";
                    if (!live || !target || typeof target.token !== "string" ||
                        !["content-box","border-box","device-pixel-content-box"].includes(box))
                        throw TypeError("Expected mounted element and a valid resize box");
                    const id=call("observeSize", this.id, target.token, box);
                    if (!id) throw Error("ResizeObserver requires layout-boxes 1 and a mounted element");
                    this.id=id;
                    this.targets.set(target.token,target);
                    watchers.add(this);
                    observers.set(id,this);
                }
                unobserve(target) {
                    if (!this.targets.delete(target.token)) return;
                    if (!this.targets.size) this.disconnect();
                    else call("unobserveSize",this.id,target.token);
                }
                disconnect() {
                    if(this.id) call("disconnectSize",this.id);
                    observers.delete(this.id);
                    watchers.delete(this);
                    this.targets.clear();
                    this.id="";
                }
            }
            const refs = (id, parent="") => live ? call("refs", id, parent).map(token => ({
                token,
                snapshot: () => live ? call("snapshot", id, token) : null,
                children: name => refs(name,token),
                request: op => live ? call("request", id, token, JSON.stringify(op)) : null
            })) : [];
            return {
                ResizeObserver, IntersectionObserver,
                afterFrame(fn){
                    if(!live || typeof fn!=="function") throw TypeError("Expected live frame callback");
                    const entry={fn,release:()=>{frames.delete(entry);afterFrame.delete(entry)}};
                    frames.add(entry);
                    afterFrame.add(entry);
                    call("afterFrame");
                    return entry.release;
                },
                get elements(){call("track");return refs},
                get watchHost(){call("track");return (read,update,ms) => {
                    let previous;
                    const id=add(() => {
                        const value=read(), key=JSON.stringify(value);
                        if(key!==previous){previous=key;update(value);}
                    },ms,true);
                    return () => clear(id);
                }},
                get revision(){call("track");return () => live ? call("revision") : 0},
                takeResult: ticket => live ? call("takeResult", ticket) : null,
                get platform(){return call("env").platform}, get arch(){return call("env").arch},
                get family(){return call("env").family}, get debug(){return call("env").debug},
                windowInfo: () => live ? call("windowInfo") : null,
                windowState: () => live ? call("windowState") : null,
                queryWindow: () => send("queryWindow"),
                requestClose: () => send("requestClose"),
                resolveClose: (id,allow) => send("resolveClose",id,allow),
                guardClose: guard => send("guardClose",guard),
                openWindow: options => live ? call("openWindow",JSON.stringify(options)) : null,
                takeWindowEvents: () => live ? call("takeWindowEvents") : [],
                postWindow: (id,text) => send("postWindow",id,text),
                currentWindow: op => send("window", JSON.stringify(op)),
                clipboard: op => send("clipboard",JSON.stringify(op)),
                takeClipboard: () => live ? call("takeClipboard") : null,
                get viewport(){call("track");return () => live ? call("viewport") : null},
                get element(){call("track");return id => ({
                    pick: () => live ? call("pick",id) : null,
                    snapshot: () => live ? call("element", id) : null,
                    act: op => send("act", id, JSON.stringify(op))
                })},
                delay: (fn,ms) => add(fn,ms,false), once: (fn,ms) => add(fn,ms,false),
                debounce: (key,fn,ms) => schedule(key,fn,ms,false),
                throttle: (key,fn,ms) => schedule(key,fn,ms,true),
                cancel: key => { if (typeof key==="string") {clear(keyed.get(key)); keyed.delete(key);} else clear(key); },
                setTimeout: (fn, ms) => add(fn, ms, false),
                setInterval: (fn, ms) => add(fn, ms, true),
                clearTimeout: clear,
                clearInterval: clear
            };
        }
    };
}
