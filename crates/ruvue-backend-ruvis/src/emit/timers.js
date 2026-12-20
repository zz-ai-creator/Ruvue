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
            const reference = (id, token) => {
                const request = op => live ? call("request", id, token, JSON.stringify(op)) : null;
                const scroll = (op, x, y) => Number.isFinite(x) && Number.isFinite(y)
                    ? request({[op]: [x, y]}) : null;
                return {
                    token, request,
                    snapshot: () => live ? call("snapshot", id, token) : null,
                    children: name => refs(name,token),
                    queueFocus: () => request("focus"),
                    queueScrollTo: (x, y) => scroll("scroll", x, y),
                    queueScrollBy: (x, y) => scroll("scrollBy", x, y),
                    queueSelection: (anchor, focus) =>
                        [anchor, focus].every(v => Number.isSafeInteger(v) && v >= 0)
                            ? request({select: [anchor, focus]}) : null
                };
            };
            const refs = (id, parent="") => live ? call("refs", id, parent).map(token => reference(id, token)) : [];
            function query(mode, input) {
                if (typeof input !== "string") throw TypeError("Expected a string");
                const rows = live ? call("mountedQuery", mode, input) : [];
                if (rows === null) throw new RangeError("Only simple #id selectors are supported");
                return rows.map(([id, token]) => reference(id, token));
            }
            const mountedDocument = Object.freeze({
                getElementById: id => query("id", id)[0] ?? null,
                querySelector: selector => query("first", selector)[0] ?? null,
                querySelectorAll: selector => query("all", selector)
            });
            return {
                get mountedDocument(){call("track");return mountedDocument},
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
