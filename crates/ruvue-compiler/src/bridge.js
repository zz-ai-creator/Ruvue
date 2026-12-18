// One lexical registry per script engine. Native work never touches JS values.
(() => {
    const tasks = new Map(), listeners = new Map(), objects = new WeakMap();
    globalThis.__rvListen = (event, fn, cleanup) => {
        if (typeof event !== "string" || !event || typeof fn !== "function")
            throw new TypeError("Expected event name and listener");
        const set = listeners.get(event) || new Set();
        listeners.set(event, set);
        const callback = value => fn(value);
        set.add(callback);
        const off = () => {
            if (set.delete(callback) && !set.size) listeners.delete(event);
        };
        if (cleanup) cleanup(off);
        return off;
    };
    const surfaces = new WeakMap();
    globalThis.__rvSurfaceId = value => {
        if (value == null) return 0;
        if (!surfaces.has(value)) throw new TypeError("Expected a live SurfaceSource from a Rust export");
        return surfaces.get(value);
    };
    function unpack(value, mode) {
        if (!mode) return;
        if (mode === 1) return value;
        const handle = Object.freeze({
            dispose() {
                surfaces.delete(handle);
                if (objects.delete(handle)) globalThis.__rvRelease(value);
            }
        });
        objects.set(handle, value);
        if (mode === 3) surfaces.set(handle, value);
        return handle;
    }
    globalThis.__rvNativeDeliver = message => {
        const [key, ok, data] = JSON.parse(message);
        if (typeof key === "string") {
            const set = listeners.get(key);
            if (set) for (const f of [...set]) if (set.has(f)) f(ok);
        } else {
            const job = tasks.get(key);
            if (!job) return;
            tasks.delete(key);
            if (ok) job.resolve(unpack(data, job.mode));
            else job.reject(new Error(data));
        }
    };
    globalThis.__rvNativeCall = (call, name, arity, asyncCall, handles, mode) => {
        function invoke(args) {
            if (args.length !== arity) throw new TypeError("Wrong arity for " + name);
            for (const i of handles) {
                if (!objects.has(args[i])) throw new TypeError("Invalid or released native handle");
                args[i] = objects.get(args[i]);
            }
            const [ok, value] = JSON.parse(call(JSON.stringify(args)));
            if (!ok) throw new Error(value);
            if (!asyncCall) return unpack(value, mode);
            return new Promise((resolve, reject) => tasks.set(value, { resolve, reject, mode }));
        }
        return asyncCall ? async (...args) => invoke(args) : (...args) => invoke(args);
    };
})();
