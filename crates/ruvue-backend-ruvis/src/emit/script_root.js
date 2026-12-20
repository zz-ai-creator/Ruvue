(__rvinitial, __rvcontext, __rvid, __rvcontextUpdate, __rvNativeScope) => {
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
    __rvNativeScope.observe = __rvobserve;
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
        let bound = __rvinitial[index] !== undefined;
        const tracker = __rvtrack(__rvid);
        const cell = Object.freeze({get value() { return __track(cell, bound); }});
        tracker.register(cell);
        __rvmodels.set(name, {
            update(next) {
                const supplied = next !== undefined;
                if (supplied || bound) source.value = supplied ? next : init[0];
                if (bound !== supplied) {
                    bound = supplied;
                    tracker.write(cell);
                }
            }
        });
        return Object.freeze({
            get isBound() { return cell.value; },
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
    function* __rvmodelResult(value) {
        // Preserve assignment and postfix results. Short-circuiting writes
        // and shadowed local bindings need no trip to the native owner.
        if (__rvqueue.length) yield;
        return value;
    }
    const __rvsync = new Map();
    // Inline callbacks can be created on every input. Their registrations
    // must not keep the closures or captured component state alive.
    const __rvtargets = new WeakMap();
    function __rvcallback(fn, action) {
        __rvtargets.set(fn, action);
        return fn;
    }
    __rvtargets.set(__rvemit, function* (...args) { yield __rvemit(...args); });
    // A parameter or block binding can shadow a top-level helper. Resolve by
    // function identity before delegating, and evaluate arguments only once.
    function __rvresolve(fn) {
        return __rvtargets.get(fn) ?? function* (...args) { return fn(...args); };
    }
    function __rvmember(receiver, read) {
        const fn = typeof read === "function" ? Reflect.apply(read, receiver, [])
            : receiver[read[read.length - 1]];
        const action = __rvtargets.get(fn);
        return function* (...args) {
            if (action) return yield* Reflect.apply(action, receiver, args);
            return Reflect.apply(fn, receiver, args);
        };
    }
    const __refs = /* @references */;
    /* @setup */
    const __rvfields = [/* @fields */];
    const __rvactions = Object.freeze({/* @actions */});
    const __rvlast = [];
    const __rvcomputed = /* @computed */;
    const __rvdeferred = new Set();
    const __rvskip = Object.freeze([]);
    function projection(eager) {
        const required = new Set(JSON.parse(eager));
        __rvdeferred.clear();
        for (const index of __rvcomputed) if (!required.has(index)) __rvdeferred.add(index);
    }
    function read(index) {
        if (!__rvdeferred.has(index)) throw Error("Not a deferred script field");
        // Add dependencies of fields actually requested by this projection.
        return __rvprojectFields(__rvid, () => JSON.stringify(__rvfields[index].value), true);
    }
    const __rvsnapshot = () => __rvprojectFields(__rvid, () => {
        if (__rvfailure) throw __rvfailure;
        const changes = [];
        for (const [index, field] of __rvfields.entries()) {
            const value = __rvdeferred.has(index) ? __rvskip : field.value;
            if (index >= __rvlast.length || !Object.is(value, __rvlast[index])) {
                changes.push([index, value]);
            }
        }
        const payload = [changes, __rvclock?.entries() ?? [[],0], __rvqueue];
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
            return JSON.stringify([[], __rvclock?.entries() ?? [[],0], __rvqueue.splice(0), [], true]);
        }
        return __rvsnapshot();
    }
    const __rvdispatch = (target, ...args) => {
        if (target === true) {
            const [name, module, ...values] = args;
            __refs.update(name, module, values);
        } else if (target === null) {
            if(args[0]===null)__rvclock.flush(args[1]);else for(const id of args)__rvclock.tick(id);
        } else if (target === false) {
            __rvcontextUpdate?.(args);
            __rvupdate(args);
        } else if (typeof target === "number") {
            __rvfields[target].value = args[0];
            if (__rvframe) {
                // A native model write resumes the same action. Publish just
                // this cell so unread computed(previous) keeps its history.
                const value = __rvfields[target].value;
                __rvlast[target] = value;
                return JSON.stringify([[[target, value]], __rvclock?.entries() ?? [[],0], []]);
            }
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
    return {projection, read, resume: __rvresume, snapshot: __rvsnapshot, dispatch: __rvdispatch, context: __rvcontext,
        release() { __rvNativeScope.close(); },
        unmount() {
            // Drain hooks before closing native resources. JS can throw any
            // value, including undefined, so track failure separately.
            let failed = false, first;
            for (const fn of __rvcleanup.splice(0)) {
                try { fn(); }
                catch (error) {
                    if (!failed) first = error;
                    failed = true;
                }
            }
            try { __rvNativeScope.close(); }
            catch (error) { if (!failed) throw error; }
            if (failed) throw first;
        }
    };
}
