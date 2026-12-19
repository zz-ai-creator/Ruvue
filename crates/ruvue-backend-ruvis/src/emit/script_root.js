(__rvinitial, __rvcontext, __rvid, __rvcontextUpdate) => {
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
    const {provide, inject} = __rvcontext;
    const __rvcleanup = [];
    const onUnmounted = fn => {
        if (typeof fn !== "function") throw TypeError("Expected an unmount callback");
        __rvcleanup.push(fn);
    };
    /* @timers */
    const __rv = __scope({}, [], [], /* @types */, false, __rvtrack(__rvid));
    const __rvraw = __rv.ref;
    const __rvmodels = new Map();
    /* @props */
    __rv.ref = (name, ...init) => {
        if (!__rvmodels.has(name)) return __rvraw(name, ...init);
        const [index, event] = __rvmodels.get(name);
        const source = __rvraw(name, __rvinitial[index] ?? init[0]);
        return Object.freeze({
            get value() { return source.value; },
            set value(next) { __rvemit(event, next); }
        });
    };
    const __rvevents = /* @events */;
    const __rvqueue = [];
    function __rvemit(name, ...args) {
        const index = __rvevents.indexOf(name);
        if (index < 0) throw TypeError("Unknown component event " + name);
        __rvqueue.push([index, args]);
    }
    const __rvsync = new Map();
    const __rvtargets = new Map();
    __rvtargets.set(__rvemit, function* (...args) { yield __rvemit(...args); });
    // A parameter or block binding can shadow a top-level helper. Resolve by
    // function identity before delegating, and evaluate arguments only once.
    function __rvresolve(fn) {
        return __rvtargets.get(fn) ?? function* (...args) { return fn(...args); };
    }
    /* @setup */
    const __rvfields = [/* @fields */];
    const __rvactions = Object.freeze({/* @actions */});
    const __rvlast = [];
    const __rvsnapshot = () => __rvprojectFields(__rvid, () => {
        if (__rvfailure) throw __rvfailure;
        const changes = [];
        for (const [index, field] of __rvfields.entries()) {
            const value = field.value;
            if (index >= __rvlast.length || !Object.is(value, __rvlast[index])) {
                changes.push([index, value]);
            }
        }
        const payload = [changes, __rvclock?.entries() ?? [], __rvqueue];
        const invalid = __rvchanged(__rvid);
        if (invalid.length) payload.push(invalid);
        const packet = JSON.stringify(payload);
        __rvqueue.length = 0;
        for (const [index, value] of changes) __rvlast[index] = value;
        return packet;
    });
    let __rvframe;
    function __rvresume() {
        const frame = __rvframe;
        __rvframe = undefined;
        if (!frame.next().done) {
            __rvframe = frame;
            // Do not force computed(previous) or publish a partial render.
            return JSON.stringify([[], __rvclock?.entries() ?? [], __rvqueue.splice(0), [], true]);
        }
        return __rvsnapshot();
    }
    const __rvdispatch = (target, ...args) => {
        if (target === null) {
            __rvclock.tick(args[0]);
        } else if (target === false) {
            __rvcontextUpdate?.(args);
            __rvupdate(args);
        } else if (typeof target === "number") {
            __rvfields[target].value = args[0];
        } else {
            if (!Object.hasOwn(__rvactions, target)) throw TypeError("Unknown script action");
            if (__rvsync.has(target)) {
                if (__rvframe) throw Error("Reentrant script action");
                __rvframe = __rvsync.get(target)(...args);
                return __rvresume();
            }
            __rvobserve(__rvactions[target](...args));
        }
        return __rvpending ? null : __rvsnapshot();
    };
    return {resume: __rvresume, snapshot: __rvsnapshot, dispatch: __rvdispatch, context: __rvcontext,
        unmount() { for (const fn of __rvcleanup.splice(0)) fn(); }
    };
}
