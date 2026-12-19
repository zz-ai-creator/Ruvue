// One setup closure, owned by the native root component.
((__rv) => {
    "use strict";
    /* @setup */
    const __rvfields = [/* @fields */];
    const __rvactions = Object.freeze({/* @actions */});
    const __rvsnapshot = () => JSON.stringify(__rvfields.map(field => field.value));
    globalThis.__rvDispatch = (target, ...args) => {
        if (typeof target === "number") {
            __rvfields[target].value = args[0];
        } else {
            if (!Object.hasOwn(__rvactions, target)) throw TypeError("Unknown script action");
            const result = __rvactions[target](...args);
            if (result && typeof result.then === "function") throw TypeError("Expected a synchronous script action");
        }
        return __rvsnapshot();
    };
    return __rvsnapshot();
})(__scope({}, [], [], /* @types */))
