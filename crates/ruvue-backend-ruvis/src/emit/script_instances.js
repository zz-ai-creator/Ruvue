// One registry for the lifetime of the worker, keyed by non-reused native serials.
(() => {
    // Publish immutable scalar snapshots only after the native view commits.
    const __rvExposed = /* @exposed */;
    function __rvReferences(fieldsByModule = __rvExposed) {
        const refs = new Map();
        return {
            get(key) {
                if (!refs.has(key)) refs.set(key, { current: null });
                const ref = refs.get(key);
                return ref.cell ??= Object.freeze({
                    get value() { return __track(ref.cell, ref.current); }
                });
            },
            update(key, module, values) {
                const ref = refs.get(key);
                const fields = module === null ? [] : fieldsByModule[module];
                if (!ref || !fields || values.length !== fields.length)
                    throw TypeError("Invalid component reference snapshot");
                ref.current = module !== null
                    ? Object.freeze(Object.fromEntries(fields.map((name, i) => [name, values[i]])))
                    : null;
            }
        };
    }
    // Dependencies are between script instances, never JS references in Rust.
    const readers = new WeakMap(), links = new Map(), dirty = new Set();
    const owners = new WeakMap(), dependencies = new WeakMap();
    // A new subscription or draining dirty IDs ends write coalescing.
    let batch = 1;
    function __rvtrack(owner) {
        return {
            get batch() { return batch; },
            register(cell) { owners.set(cell, owner); },
            derived(cell, deps) { dependencies.set(cell, deps); },
            write(cell) {
                dirty.add(owner);
                for (const id of readers.get(cell) ?? []) dirty.add(id);
            }
        };
    }
    function unlink(id) {
        for (const ids of links.get(id) ?? []) ids.delete(id);
        links.delete(id);
        dirty.delete(id);
    }
    // Validation of cached computed values may read obsolete inputs. Subscribe
    // only to the graph left by the final, successful projection.
    function __rvprojectFields(id, fn, extend = false) {
        const previous = __reading;
        const roots = new Map();
        __reading = roots;
        let value;
        try { value = fn(); } finally { __reading = previous; }
        const next = new Set(extend ? links.get(id) : undefined);
        const seen = new Set(roots.keys());
        for (const cell of seen) {
            const deps = dependencies.get(cell);
            if (deps) {
                for (const dep of deps.keys()) seen.add(dep);
            } else if (owners.has(cell) && owners.get(cell) !== id) {
                let ids = readers.get(cell);
                if (!ids) readers.set(cell, ids = new Set());
                next.add(ids);
            }
        }
        for (const ids of links.get(id)) if (!next.has(ids)) ids.delete(id);
        for (const ids of next) ids.add(id);
        links.set(id, next);
        ++batch;
        return value;
    }
    function __rvchanged(id) {
        dirty.delete(id);
        const others = [...dirty];
        dirty.clear();
        ++batch;
        return others;
    }
    globalThis.__rvBridgeDirty = () => JSON.stringify(__rvchanged(-1));
    /* @web */
    const create = [/* @factories */];
    globalThis.__rvInstall = (index, build) => {
        create[index] = build(__rvtrack, __rvReferences, __rvprojectFields, __rvchanged);
    };
    const live = new Map();
    // Termination in V8 can bypass JS catch and finally blocks.
    const mounting = new Map();
    globalThis.__rvLiveInstances = () => JSON.stringify([...live.keys()]);
    globalThis.__rvMount = (id, module, parent, count, eager, ...props) => {
        let inherited = parent === null ? null : live.get(parent).context;
        let update;
        if (count) {
            const keys = props.splice(0, count);
            const offset = props.length - count;
            if (offset < 0) throw TypeError("Missing native context");
            const layer = __context(inherited);
            const tracker = __rvtrack(id);
            const setters = keys.map((key, i) => {
                let value = props[offset + i];
                const cell = Object.freeze({get value() { return __track(cell, value); }});
                tracker.register(cell);
                layer.provide(key, cell);
                return next => {
                    if (Object.is(value, next)) return;
                    value = next;
                    tracker.write(cell);
                };
            });
            update = next => setters.forEach((set, i) => set(next[offset + i]));
            inherited = layer;
        }
        const context = __context(inherited);
        links.set(id, new Set());
        const scope = globalThis.__rvBridgeScope(() => dirty.add(id));
        mounting.set(id, scope);
        try {
            const instance = create[module](props, context, id, update, scope, __newTimers);
            instance.projection(eager);
            const initial = instance.snapshot();
            live.set(id, instance);
            mounting.delete(id);
            return initial;
        } catch (error) {
            mounting.delete(id);
            scope.close();
            unlink(id);
            throw error;
        }
    };
    globalThis.__rvUnmount = id => {
        const instance = live.get(id);
        live.delete(id);
        try { instance.unmount(); } finally { unlink(id); }
        return JSON.stringify(__rvchanged(id));
    };
    globalThis.__rvReleaseInstance = id => {
        const instance = live.get(id);
        live.delete(id);
        const pending = mounting.get(id);
        mounting.delete(id);
        try { pending?.close(); instance?.release(); } finally { unlink(id); }
    };
    globalThis.__rvProjection = (id, eager) => live.get(id).projection(eager);
    globalThis.__rvRead = (id, field) => live.get(id).read(field);
    globalThis.__rvResume = id => live.get(id).resume();
    globalThis.__rvClockTick = (id, timer) => live.get(id).tick(timer);
    globalThis.__rvSnapshot = id => live.get(id).snapshot();
    globalThis.__rvDispatch = (id, ...args) => live.get(id).dispatch(...args);
})();
