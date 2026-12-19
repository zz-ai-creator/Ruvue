// One setup closure, owned by the native root component.
((__rv) => {
    "use strict";
    let __rvpending = 0;
    let __rvfailure;
    function __rvobserve(result) {
        if (!result || typeof result.then !== "function") return;
        ++__rvpending;
        Promise.resolve(result).then(
            () => { --__rvpending; },
            error => {
                --__rvpending;
                __rvfailure ??= new Error("Script action rejected: " + String(error));
            }
        );
    }
    /* @timers */
    /* @setup */
    const __rvfields = [/* @fields */];
    const __rvactions = Object.freeze({/* @actions */});
    const __rvlast = [];
    const __rvsnapshot = () => {
        if (__rvfailure) throw __rvfailure;
        const changes = [];
        for (const [index, field] of __rvfields.entries()) {
            const value = field.value;
            if (index >= __rvlast.length || !Object.is(value, __rvlast[index])) {
                changes.push([index, value]);
            }
        }
        const packet = JSON.stringify([changes, __rvclock?.entries() ?? []]);
        for (const [index, value] of changes) __rvlast[index] = value;
        return packet;
    };
    globalThis.__rvSnapshot = __rvsnapshot;
    globalThis.__rvDispatch = (target, ...args) => {
        if (target === null) {
            globalThis.__rvClockTick(args[0]);
        } else if (typeof target === "number") {
            __rvfields[target].value = args[0];
        } else {
            if (!Object.hasOwn(__rvactions, target)) throw TypeError("Unknown script action");
            __rvobserve(__rvactions[target](...args));
        }
        return __rvpending ? null : __rvsnapshot();
    };
    return __rvsnapshot();
})(__scope({}, [], [], /* @types */))
