// Native clocks own deadlines. Only the script worker invokes callbacks.
function __newTimers(observe) {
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
            let live = true;
            function clear(id) {
                if (owned.delete(id)) tasks.delete(id);
            }
            if (dispose) dispose(() => {
                for (const row of listeners.values()) detach(row);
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
            let clock;
            function forget(row) {
                listeners.delete(row.id);
                if (!listeners.size) { clear(clock); clock = undefined; }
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
                    try { row.fn.call(row.el, Object.freeze({type:notice.type, currentTarget:row.el,
                        targetId:notice.targetId, eventPhase:notice.eventPhase})); }
                    catch (e) { error ??= e; }
                }
                for (const id of retired) {
                    const row = listeners.get(id);
                    if (row) forget(row);
                }
                if (error) throw error;
            }
            function listener(el,type,fn,options,remove) {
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
                listeners.set(id,{type,capture,once,el,fn,id});
                if (!clock) clock=add(deliver,16,true);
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
            const nativeHandles = new WeakMap();
            class WebElement {
                constructor(token) {Object.defineProperty(this,"token",{value:token,enumerable:true})}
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
                get classList(){return web(this.token,"classes")}
                get readOnly(){return !!web(this.token,"readOnly")}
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
                scrollTo(x,y){return !!web(this.token,{scrollTo:[x,y]})}
                scrollBy(x,y){return !!web(this.token,{scrollBy:[x,y]})}
                scrollIntoView(){return !!web(this.token,"scrollIntoView")}
                setSelectionRange(a,b){return !!web(this.token,{setSelectionRange:[a,b]})}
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
                references.set(token,weak ? new WeakRef(element) : element);
                return element;
            }
            return {
                takeWebError: () => live ? call("takeWebError") : null,
                document: {
                    querySelector: first => reference(web("0",{first})?.[0]),
                    querySelectorAll: all => (web("0",{all}) || []).map(reference),
                    getElementById: byId => reference(web("0",{byId})?.[0]),
                    get activeElement(){return reference(web("0","active")?.[0])}
                },
                getComputedStyle: el => web(el.token,"style"),
                watchHost: watch,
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
                viewport: () => live ? call("viewport") : null,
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
