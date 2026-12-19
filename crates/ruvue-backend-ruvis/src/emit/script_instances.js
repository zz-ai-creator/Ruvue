// One registry for the lifetime of the worker, keyed by non-reused native serials.
(() => {
    const create = [/* @factories */];
    const live = new Map();
    globalThis.__rvMount = (id, module, ...props) => {
        const instance = create[module](props);
        const initial = instance.snapshot();
        live.set(id, instance);
        return initial;
    };
    globalThis.__rvRelease = id => { live.delete(id); };
    globalThis.__rvSnapshot = id => live.get(id).snapshot();
    globalThis.__rvDispatch = (id, ...args) => live.get(id).dispatch(...args);
})();
