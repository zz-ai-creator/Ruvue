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
            function queries(token) {
                return {
                    querySelector: first => reference(web(token,{first})?.[0]),
                    querySelectorAll: all => (web(token,{all}) || []).map(reference)
                };
            }
            const listeners = new Map();
            let clock;
            function forget(row) {
                listeners.delete(row.id);
                if (!listeners.size) { clear(clock); clock = undefined; }
            }
            function detach(row) {
                forget(row);
                web(row.el.token,{unsubscribe:row.id});
                call("events",JSON.stringify([row.id]));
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
                const capture = typeof options === "boolean" ? options : !!options?.capture;
                for (const row of listeners.values()) {
                    if (row.el.token===el.token && row.type===type && row.fn===fn && row.capture===capture) {
                        if (remove) detach(row);
                        return;
                    }
                }
                if (remove || fn==null) return;
                if (typeof fn!=="function") throw TypeError("Expected event callback");
                const once=!!options?.once, id=call("subscription");
                if (!web(el.token,{subscribe:[type,capture,once,id]}))
                    throw RangeError("Unsupported event or unavailable target: "+type);
                listeners.set(id,{type,capture,once,el,fn,id});
                if (!clock) clock=add(deliver,16,true);
            }
            function reference(token) {
                if (!token) return null;
                const read = op => web(token, op);
                const request = op => live ? call("native",token,JSON.stringify(op)) : null;
                return {
                    token, ...queries(token),
                    addEventListener(type,fn,options){listener(this,type,fn,options,false)},
                    removeEventListener(type,fn,options){listener(this,type,fn,options,true)},
                    get isConnected(){return !!read("connected")},
                    get parentElement(){return reference(read("parent")?.[0])},
                    get classList(){return read("classes")},
                    get readOnly(){return !!read("readOnly")},
                    get scrollTop(){return read("scrollTop")},
                    get scrollLeft(){return read("scrollLeft")},
                    get selectionStart(){return read("selection")?.[0] ?? null},
                    get selectionEnd(){return read("selection")?.[1] ?? null},
                    get selectedText(){return read("selectedText")},
                    matches: matches => !!read({matches}),
                    closest: closest => reference(read({closest})?.[0]),
                    getBoundingClientRect: () => read("rect"),
                    observeLayout: () => read("layout"),
                    watchLayout: (update,ms) => watch(() => read("layout"),update,ms),
                    focus: () => !!read("focus"),
                    scrollTo: (x,y) => !!read({scrollTo:[x,y]}),
                    scrollBy: (x,y) => !!read({scrollBy:[x,y]}),
                    scrollIntoView: () => !!read("scrollIntoView"),
                    setSelectionRange: (a,b) => !!read({setSelectionRange:[a,b]}),
                    select: () => !!read("select"),
                    insertText: insertText => !!read({insertText}),
                    undo: () => !!read("undo"),
                    native: {
                        collection: value => request({collection:value}),
                        listen: value => request({listen:value}),
                        canvas: value => request({canvas:value}),
                        drawing: value => request({drawing:value}),
                        profile: value => request({profile:value}),
                        motion: value => request({motion:value}),
                        measure: value => request({measure:value}),
                        announce: value => request({announce:value}),
                        pick: value => request({pick:value}),
                        report: () => request("report"),
                        nextFrame: () => request("nextFrame"),
                        cut: () => request("cut"),
                        copy: () => request("copy"),
                        paste: () => request("paste"),
                    }
                };
            }
            return {
                document: {
                    ...queries("0"),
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
