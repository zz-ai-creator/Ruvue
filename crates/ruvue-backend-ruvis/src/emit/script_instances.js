// One registry for the lifetime of the worker, keyed by non-reused native serials.
(() => {
    // Dependencies are between script instances, never JS references in Rust.
    const readers = new WeakMap(), links = new Map(), dirty = new Set();
    let reading;
    function __rvtrack(owner) {
        return {
            read(cell) {
                if (reading === undefined || reading === owner) return;
                let ids = readers.get(cell);
                if (!ids) readers.set(cell, ids = new Set());
                ids.add(reading);
                links.get(reading).add(ids);
            },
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
    function collect(id, fn) {
        reading = id;
        try { return fn(); } finally { reading = undefined; }
    }
    function __rvchanged(id) {
        dirty.delete(id);
        const others = [...dirty];
        dirty.clear();
        return others;
    }
    const create = [/* @factories */];
    const live = new Map();
    globalThis.__rvMount = (id, module, parent, ...props) => {
        const context = __context(parent === null ? null : live.get(parent).context);
        links.set(id, new Set());
        try {
            const instance = collect(id, () => create[module](props, context, id));
            const initial = collect(id, instance.snapshot);
            live.set(id, instance);
            return initial;
        } catch (error) {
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
    globalThis.__rvRelease = id => { live.delete(id); unlink(id); };
    globalThis.__rvSnapshot = id => collect(id, live.get(id).snapshot);
    globalThis.__rvDispatch = (id, ...args) => collect(id, () => live.get(id).dispatch(...args));
})();
