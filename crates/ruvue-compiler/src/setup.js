// A component instance holds lexical JS state. Model slots are shared only
// for explicit two-way bindings between instances.
const __slots = new Map();
const __derivations = [];
let __reading;
function __track(cell, value) {
    if (__reading) __reading.set(cell, value);
    return value;
}
function __scope(ids, arrays, supplied) {
    function slot(key) {
        const index = ids[key];
        if (__slots.has(index)) return __slots.get(index);
        const raw = globalThis.__rvRef(index);
        const list = arrays.includes(key);
        let encoded, decoded;
        const cell = Object.freeze({
            get value() {
                const v = raw.value;
                if (!list) return __track(cell, v);
                if (v !== encoded) {
                    decoded = JSON.parse(v);
                    encoded = v;
                }
                return __track(cell, decoded);
            },
            set value(v) {
                raw.value = list ? JSON.stringify(v) : v;
            }
        });
        __slots.set(index, cell);
        return cell;
    }
    return {
        event(types, listener) {
            return (...args) => {
                if (args.length !== types.length || types.some((type, i) => {
                    const v = args[i];
                    if (type === "int") return (v | 0) !== v;
                    if (type === "float") return !Number.isFinite(v);
                    return typeof v !== (type === "bool" ? "boolean" : type);
                })) throw TypeError("Event argument type mismatch");
                listener?.(...args);
            };
        },
        input(key, initial) {
            if (initial !== undefined && !supplied.includes(key) && !__slots.has(ids[key])) slot(key).value = initial;
            const cell = slot(key);
            return Object.freeze({ get value() { return cell.value; } });
        },
        ref(key, initial) {
            const fresh = !__slots.has(ids[key]);
            const cell = slot(key);
            if (fresh && !supplied.includes(key)) cell.value = initial;
            return cell;
        },
        computed(key, fn) {
            const output = slot(key);
            let deps, cached, running = false;
            function evaluate() {
                if (running) throw Error("Computed cycle at " + key);
                running = true;
                const outer = __reading;
                __reading = undefined;
                try {
                    if (deps) {
                        let valid = true;
                        for (const [dep, previous] of deps) {
                            if (!Object.is(dep.value, previous)) { valid = false; break; }
                        }
                        if (valid) return cached;
                    }
                    __reading = new Map();
                    cached = fn();
                    deps = __reading;
                    return cached;
                } finally {
                    __reading = outer;
                    running = false;
                }
            }
            const cell = Object.freeze({ get value() { return __track(cell, evaluate()); } });
            let last;
            __derivations.push(() => {
                const next = evaluate();
                if (next === undefined || !Object.is(last, next)) output.value = next;
                last = next;
            });
            return cell;
        }
    };
}
globalThis.__rvEvent_refreshBindings = () => {};
globalThis.__rvDerive = () => { for (const update of __derivations) update(); };
