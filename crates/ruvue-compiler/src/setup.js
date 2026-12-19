// A component instance holds lexical JS state. Model slots are shared only
// for explicit two-way bindings between instances.
const __slots = new Map();
let __nextId = 0;
function useId() {
    return "rv-" + (++__nextId);
}
const __derivations = [];
let __reading;
function __track(cell, value) {
    if (__reading) __reading.set(cell, value);
    return value;
}
function __checkValue(type, value) {
    if (type.endsWith("?")) {
        if (value === undefined) return value;
        type = type.slice(0, -1);
    }
    if (type.endsWith("[]")) {
        if (!Array.isArray(value)) throw TypeError("Expected " + type + " component value");
        const item = type.slice(0, -2);
        if (item.startsWith("{")) {
            const fields = Object.entries(JSON.parse(item));
            for (const row of value) {
                if (!row || typeof row !== "object" || Array.isArray(row)) throw TypeError("Expected a record");
                for (const [name, [kind, optional]] of fields) {
                    if (optional && !Object.hasOwn(row, name)) continue;
                    if (!Object.hasOwn(row, name)) throw TypeError("Missing row field " + name);
                    __checkValue(kind, row[name]);
                }
            }
        } else if (item) for (const v of value) __checkValue(item, v);
    } else if (type === "int" ? (value | 0) !== value :
        type === "float" ? !Number.isFinite(value) :
        typeof value !== (type === "bool" ? "boolean" : type))
        throw TypeError("Expected " + type + " component value");
    return value;
}
function __derivedCell(key, fn, history, observe) {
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
            cached = history ? fn(cached) : fn();
            deps = __reading;
            observe?.derived(cell, deps);
            return cached;
        } finally {
            __reading = outer;
            running = false;
        }
    }
    const cell = Object.freeze({ get value() { return __track(cell, evaluate()); } });
    return cell;
}
function __scope(ids, arrays, supplied, vectors = {}, autoDerive = true, observe) {
    const locals = new Map();
    const has = key => Object.prototype.hasOwnProperty.call(vectors, key) ? locals.has(key) : __slots.has(ids[key]);
    function slot(key) {
        if (Object.prototype.hasOwnProperty.call(vectors, key)) {
            if (!locals.has(key)) {
                const type = vectors[key];
                let current, notified;
                const cell = Object.freeze({
                    get value() {
                        return __reading ? __track(cell, current) : current;
                    },
                    set value(v) {
                        // Repeated writes still validate and become visible immediately.
                        const next = type === "int" && typeof v === "number" && (v | 0) === v
                            ? v : __checkValue(type, v);
                        if (observe && (!notified || notified !== observe.batch) && !Object.is(next, current)) {
                            observe.write(cell);
                            notified = observe.batch;
                        }
                        current = next;
                    }
                });
                observe?.register(cell);
                locals.set(key, cell);
            }
            return locals.get(key);
        }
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
        project(key, value) {
            if (globalThis.__rvProject && !arrays.includes(key) && !Object.hasOwn(vectors, key)) {
                globalThis.__rvProject(ids[key], value);
            } else {
                slot(key).value = value;
            }
        },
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
            if (initial !== undefined && !supplied.includes(key) && !has(key)) slot(key).value = initial;
            const cell = slot(key);
            return Object.freeze({ get value() { return cell.value; } });
        },
        ref(key, initial) {
            const fresh = !has(key);
            const cell = slot(key);
            if (fresh && arguments.length > 1 && !supplied.includes(key)) cell.value = initial;
            return cell;
        },
        computed(key, fn, history, editor) {
            const output = slot(key);
            const cell = __derivedCell(key, fn, history, observe);
            let last;
            if (autoDerive) __derivations.push(() => {
                const next = cell.value;
                if (next === undefined || !Object.is(last, next) ||
                    (editor && !Object.is(output.value, next))) output.value = next;
                last = next;
            });
            return cell;
        }
    };
}
globalThis.__rvEvent_refreshBindings = () => {};
globalThis.__rvDerive = () => { for (const update of __derivations) update(); };

// Services live only in JS. Keep refs and callbacks by identity.
function __context(parent) {
    const values = new Map();
    const check = key => {
        if (typeof key !== "string" && typeof key !== "symbol")
            throw TypeError("Expected a string or symbol context key");
    };
    return {
        parent, values,
        provide(key, value) {
            check(key);
            values.set(key, value);
        },
        inject(key, fallback, factory = false) {
            check(key);
            for (let owner = parent; owner; owner = owner.parent) {
                if (owner.values.has(key)) return owner.values.get(key);
            }
            return factory && typeof fallback === "function" ? fallback() : fallback;
        }
    };
}
