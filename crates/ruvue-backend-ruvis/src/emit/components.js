// One registry per worker. Site IDs are static, row keys identify dynamic instances.
function __references() {
    const refs = new Map();
    return {
        get(name) {
            if (!refs.has(name)) {
                const state = { current: null };
                const cell = Object.freeze({ get value() { return __track(cell, state.current); } });
                refs.set(name, { state, cell });
            }
            return refs.get(name).cell;
        },
        begin() { for (const {state} of refs.values()) state.next = null; },
        list(name) {
            refs.get(name).state.next = [];
        },
        add(name, many, entry) {
            const {state} = refs.get(name);
            if (many) (state.next ??= []).push(entry);
            else state.next = entry;
        },
        commit() {
            for (const {state} of refs.values()) {
                const next = state.next;
                if (Array.isArray(next)) {
                    state.many = true;
                    if (next.length === state.current?.length && next.every((item,i) => item === state.current[i])) continue;
                    state.current = Object.freeze(next);
                } else state.current = state.many ? Object.freeze([]) : next;
            }
        }
    };
}
let __rvRecordEmission;
function __components(rootRefs,root, callbacks, sites, lists) {
    const live = new Map();
    let serial = 0;
    const getKey = (site, key) => site + ":" + key;
    const checked = (type, value) => {
        if (type === "int" ? (value | 0) !== value :
            type === "float" ? !Number.isFinite(value) :
            typeof value !== (type === "bool" ? "boolean" : type))
            throw TypeError("Expected " + type + " component value");
        return value;
    };
    // Only the native transport requires a concrete scalar for an absent field.
    const empty = type => type === "string" ? "" : type === "bool" ? false : 0;
    function mount(site, key, row, parent) {
        const instance = { version: ++serial, row, cells: Object.create(null), cleanup: [], active: true };
        const cell = path => {
            if (path.startsWith(".")) return { get value() { return instance.row[path.slice(1)]; } };
            return root(path);
        };
        const read = (field, initial) => {
            const arg = site.args[field];
            return arg ? (arg.path ? cell(arg.path).value : arg.literal) : initial;
        };
        instance.notify = (field, next) => {
            if (site.models[field]) __rvRecordEmission?.(site.models[field], [next], site.id, key);
            const upstream = site.args[field]?.parentModel;
            if (upstream) parent.notify(upstream, next);
            const handler = site.events[site.models[field]];
            if (handler) (parent ? parent.handlers : callbacks)[handler](next);
        };
        const api = {
            input(field, initial) {
                return instance.cells[field] = Object.freeze({
                    get value() {
                        const value = read(field, initial);
                        return value === undefined ? value : checked(site.types[field], value);
                    }
                });
            },
            ref(field, value) {
                const arg = site.args[field];
                const type = site.types[field];
                const event = site.models[field];
                const path = site.fields[field];
                const source = arg ? cell(arg.path) : path && !path.startsWith(".") ? root(path) : null;
                let absent = !arg && value === undefined && !!event;
                if (!arg) {
                    if (!absent) checked(type, value);
                    if (source) source.value = absent ? empty(type) : value;
                }
                return instance.cells[field] = {
                    get value() {
                        if (!source) return value;
                        const current = source.value;
                        if (absent && current === empty(type)) return undefined;
                        absent = false;
                        return current;
                    },
                    set value(next) {
                        if (!instance.active) return;
                        checked(arg?.integer ? "int" : type, next);
                        if (Object.is(this.value, next)) return;
                        absent = false;
                        if (source) source.value = next;
                        else value = next;
                        if (event) instance.notify(field, next);
                    }
                };
            },
            computed(field, fn) {
                let running = false;
                return instance.cells[field] = Object.freeze({
                    get value() {
                        if (running) throw Error("Computed cycle at " + field);
                        running = true;
                        try { return checked(site.types[field], fn()); }
                        finally { running = false; }
                    }
                });
            },
            event(field, types) {
                return (...args) => {
                    if (!instance.active) return;
                    if (args.length !== types.length) throw TypeError("Invalid event arity: " + field);
                    args.forEach((value, i) => checked(types[i], value));
                    __rvRecordEmission?.(field, args, site.id, key);
                    const handler = site.events[field];
                    if (handler) (parent ? parent.handlers : callbacks)[handler](...args);
                };
            }
        };
        instance.refs = __references();
        instance.handlers = site.setup(api, fn => {
            if (typeof fn !== "function") throw TypeError("Expected a cleanup function");
            instance.cleanup.push(fn);
        }, instance.refs);
        if (site.reference) {
            const exposed = Object.create(null);
            for (const [name, field] of Object.entries(site.expose)) {
                const cell = instance.cells[field];
                Object.defineProperty(exposed, name, { enumerable: true, get() {
                    return instance.active ? __track(cell,cell.value) : undefined;
                }});
            }
            instance.exposed = Object.freeze(exposed);
        }
        return instance;
    }
    const tracked = sites.some(site => site.reference);
    const refresh = tracked ? __derivations.slice() : [];
    const sync = () => {
        const owners = [];
        if (tracked) rootRefs.begin();
        const keep = new Set();
        const rows = Object.create(null);
        for (const [target, source] of Object.entries(lists))
            rows[target] = root(source).value.map(row => ({ ...row }));
        for (const site of sites) {
            const group = site.list ? rows[site.list] : [null];
            if (site.reference && site.list && !site.parentList) {
                const owner = site.parent ? live.get(getKey(site.parent, ""))?.refs : rootRefs;
                owner?.list(site.reference);
            }
            for (const row of group) {
                const key = row ? String(row[site.key]) : "";
                const id = getKey(site.id, key);
                const parentId = getKey(site.parent, site.parentList ? key : "");
                if (site.parent && !keep.has(parentId)) continue;
                if (!site.conditions.every(p => p.startsWith(".") ? row[p.slice(1)] : root(p).value)) continue;
                if (keep.has(id)) throw Error("Duplicate component key " + key);
                keep.add(id);
                let inst = live.get(id);
                if (!inst) {
                    inst = mount(site, key, row, live.get(parentId));
                    live.set(id, inst);
                }
                inst.row = row;
                if (site.ownsRefs) owners.push([inst, site, row]);
                if (tracked) {
                    inst.refs.begin();
                    if (site.reference) {
                        const owner = site.parent ? live.get(parentId).refs : rootRefs;
                        owner.add(site.reference, !!site.list && !site.parentList, inst.exposed);
                    }
                }
                if (row) row[site.generation.slice(1)] = inst.version;
                else root(site.generation).value = inst.version;
                for (const [field, path] of Object.entries(site.fields)) {
                    const value = inst.cells[field].value ?? empty(site.types[field]);
                    if (path.startsWith(".")) row[path.slice(1)] = value;
                    else root(path).value = value;
                }
            }
        }
        for (const [id, inst] of [...live].reverse()) {
            if (keep.has(id)) continue;
            live.delete(id);
            inst.refs.begin();
            inst.refs.commit();
            try { for (const dispose of inst.cleanup.reverse()) dispose(); }
            finally { inst.active = false; }
        }
        if (tracked) {
            rootRefs.commit();
            for (const inst of live.values()) inst.refs.commit();
            // A child's exposed fields are available only after the mount pass.
            for (const [inst, site, row] of owners.reverse()) {
                for (const [field, path] of Object.entries(site.fields)) {
                    if (!site.derived.includes(field)) continue;
                    const value = inst.cells[field].value;
                    if (path.startsWith(".")) row[path.slice(1)] = value;
                    else root(path).value = value;
                }
            }
            for (const derive of refresh) derive();
        }
        for (const [target, values] of Object.entries(rows)) root(target).value = values;
    };
    globalThis.__rvNativeModel = (site, key, version, field, value) => {
        const inst = live.get(getKey(site, key));
        if (inst?.active && String(inst.version) === version) inst.notify(field, value);
    };
    __derivations.push(sync);
    return (site, name, key = "", version) => {
        const instance = live.get(getKey(site, key));
        if (!instance?.active || String(instance.version) !== version) return;
        if (name.startsWith(":")) {
            const flag = instance.cells[name.slice(1)];
            flag.value = !flag.value;
        } else instance.handlers[name]();
    };
}
