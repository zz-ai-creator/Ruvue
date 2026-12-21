// One lexical registry per script engine. Native work never touches JS values.
(() => {
    const tasks = new Map(), listeners = new Map(), objects = new WeakMap();
    // A mixed instance can leave while the worker and its other components
    // continue running. Keep only the result mode for cancelled native work.
    globalThis.__rvBridgeScope = touch => ({
        live: true, touch, handles: new Set(), listeners: new Set(),
        close() {
            this.live = false;
            let failed = false, reason;
            const attempt = fn => {
                try { fn(); }
                catch (error) { if (!failed) reason = error; failed = true; }
            };
            for (const off of this.listeners) attempt(off);
            this.listeners.clear();
            for (const [id, job] of tasks) {
                if (job.scope === this) tasks.set(id, {cancelled: true, mode: job.mode});
            }
            for (const handle of this.handles) attempt(handle.dispose);
            this.handles.clear();
            if (failed) throw reason;
        }
    });
    globalThis.__rvListen = (event, fn, cleanup, scope) => {
        if (scope && !scope.live) throw Error("Native component closed");
        if (typeof event !== "string" || !event || typeof fn !== "function")
            throw new TypeError("Expected event name and listener");
        const set = listeners.get(event) || new Set();
        listeners.set(event, set);
        const callback = value => {
            if (scope && !scope.live) return;
            scope?.touch();
            const result = fn(value);
            scope?.observe?.(result);
        };
        set.add(callback);
        const off = () => {
            scope?.listeners.delete(off);
            if (set.delete(callback) && !set.size) listeners.delete(event);
        };
        scope?.listeners.add(off);
        if (cleanup) cleanup(off);
        return off;
    };
    const surfaces = new WeakMap();
    globalThis.__rvSurfaceId = value => {
        if (value == null) return 0;
        if (!surfaces.has(value)) throw new TypeError("Expected a live SurfaceSource from a Rust export");
        return surfaces.get(value);
    };
    function unpack(value, mode, scope) {
        if (!mode) return;
        if (mode === 1) return value;
        const handle = Object.freeze({
            dispose() {
                scope?.handles.delete(handle);
                surfaces.delete(handle);
                if (objects.delete(handle)) globalThis.__rvRelease(value);
            }
        });
        scope?.handles.add(handle);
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
            if (job.cancelled || job.scope?.live === false) {
                if (ok && job.mode >= 2) globalThis.__rvRelease(data);
                return;
            }
            job.scope?.touch();
            if (ok) job.resolve(unpack(data, job.mode, job.scope));
            else job.reject(new Error(data));
        }
    };
    globalThis.__rvNativeCall = (call, name, arity, asyncCall, handles, mode, scope) => {
        function invoke(args) {
            if (scope && !scope.live) throw Error("Native component closed");
            if (args.length !== arity) throw new TypeError("Wrong arity for " + name);
            for (const i of handles) {
                if (!objects.has(args[i])) throw new TypeError("Invalid or released native handle");
                args[i] = objects.get(args[i]);
            }
            const [ok, value] = JSON.parse(call(JSON.stringify(args)));
            if (!ok) throw new Error(value);
            if (!asyncCall) return unpack(value, mode, scope);
            return new Promise((resolve, reject) => tasks.set(value, { resolve, reject, mode, scope }));
        }
        return asyncCall ? async (...args) => invoke(args) : (...args) => invoke(args);
    };
})();
