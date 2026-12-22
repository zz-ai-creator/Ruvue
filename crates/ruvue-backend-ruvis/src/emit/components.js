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

function __components(rootContext,rootRefs,root, callbacks, sites, lists, publish = (key, value) => { root(key).value = value; }) {
    const live = new Map();
    function retire(keep) {
        let changed = false, failed = false, failure;
        function attempt(fn) {
            try { fn(); }
            catch (error) { if (!failed) failure = error; failed = true; }
        }
        // Remove children first. A throwing callback must not strand its siblings.
        for (const [id, inst] of [...live].reverse()) {
            if (keep.has(id)) continue;
            live.delete(id);
            changed = true;
            attempt(() => { inst.refs.begin(); inst.refs.commit(); });
            for (const dispose of inst.cleanup.splice(0).reverse()) attempt(dispose);
            inst.active = false;
        }
        if (failed) throw failure;
        return changed;
    }
    globalThis.__rvDisposeSession = () => {
        try { retire(new Set()); }
        finally { rootRefs.begin(); rootRefs.commit(); }
    };
    let serial = 0;
    const getKey = (site, key) => site + ":" + key;
    const checked = __checkValue;
    // Only the native transport requires a concrete scalar for an absent field.
    const empty = type => type.endsWith("[]") ? [] : type === "string" ? "" : type === "bool" ? false : 0;
    function mount(site, key, row, parent, context) {
        function notify(handler, ...args) {
            if (!handler) return;
            const fn = (parent ? parent.handlers : callbacks)[handler];
            if (Object.hasOwn(fn, "__rvRow")) fn.__rvRow(key, ...args);
            else fn(...args);
        }
        let emittedOnce;
        function notifyEvent(name, ...args) {
            notify(site.events[name], ...args);
            const once = site.events[name + ".once"];
            if (once && !emittedOnce?.has(name)) {
                (emittedOnce ??= new Set()).add(name);
                notify(once, ...args);
            }
        }
        const instance = { site, version: ++serial, row, cells: Object.create(null), cleanup: [], active: true };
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
            if (upstream) {
                if (parent.site.args[upstream]?.supplied) parent.cells[upstream].value = next;
                else parent.notify(upstream, next);
            }
            notifyEvent(site.models[field], next);
        };
        // A model prop plus an update listener delegates acceptance to the parent.
        // A seed alone is local until the upstream value changes.
        const suppliedModel = (field, initial, type, event) => {
            const controlled = !!(site.events[event] || site.events[event + ".once"]);
            let last = read(field, initial);
            let local = last;
            return {
                get isBound() { return true; },
                get value() {
                    const next = read(field, initial);
                    if (!Object.is(next, last)) local = last = next;
                    return __track(this, local === undefined ? local : checked(type, local));
                },
                set value(next) {
                    if (!instance.active) return;
                    checked(type, next);
                    if (Object.is(this.value, next)) return;
                    if (!controlled) local = next;
                    instance.notify(field, next);
                }
            };
        };
        const api = {
            input(field, initial) {
                return instance.cells[field] = Object.freeze({
                    get value() {
                        const value = read(field, initial);
                        return __track(this, value === undefined ? value : checked(site.types[field], value));
                    }
                });
            },
            ref(field, value) {
                const arg = site.args[field];
                const type = site.types[field];
                const event = site.models[field];
                if (arg?.supplied) {
                    return instance.cells[field] = suppliedModel(field, value, type, event);
                }
                const path = site.fields[field];
                const source = arg ? cell(arg.path) : path && !path.startsWith(".") ? root(path) : null;
                const fallback = empty(type);
                let absent = !arg && value === undefined && !!event;
                if (!arg) {
                    if (!absent) checked(type, value);
                    if (source) source.value = absent ? fallback : value;
                }
                return instance.cells[field] = {
                    get isBound() { return !!arg; },
                    get value() {
                        if (!source) return __track(this, value);
                        const current = source.value;
                        if (absent && current === fallback) return __track(this, undefined);
                        absent = false;
                        return __track(this, type.endsWith("[]") ? checked(type, current) : current);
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
            computed(field, fn, history) {
                // Keep previous values local to the mounted instance. Repeated
                // reads during projection must not advance the getter.
                if (history) {
                    return instance.cells[field] = __derivedCell(field,
                        previous => checked(site.types[field], fn(previous)), true);
                }
                let running = false;
                return instance.cells[field] = Object.freeze({
                    get value() {
                        if (running) throw Error("Computed cycle at " + field);
                        // A history getter must collect the underlying dependencies
                        // even if a sibling read this projection earlier.
                        const memo = __reading ? undefined : instance.projection;
                        if (memo && field in memo) return memo[field];
                        running = true;
                        try {
                            const value = checked(site.types[field], fn());
                            if (memo && typeof value !== "object") memo[field] = value;
                            return value;
                        }
                        finally { running = false; }
                    }
                });
            },
            event(field, types) {
                return (...args) => {
                    if (!instance.active) return;
                    if (types !== null) {
                        if (args.length !== types.length) throw TypeError("Invalid event arity: " + field);
                        args.forEach((value, i) => __rvCheckEvent(types[i], value, checked));
                    }
                    __rvRecordEmission?.(field, args, site.id, key);
                    notifyEvent(field, ...args);
                };
            }
        };
        instance.refs = __references();
        instance.context = __context(context);
        const scope = globalThis.__rvBridgeScope?.(() => {});
        if (scope) {
            instance.cleanup.push(() => scope.close());
        }
        try {
            instance.handlers = site.setup(api, fn => {
                if (typeof fn !== "function") throw TypeError("Expected a cleanup function");
                instance.cleanup.push(fn);
            }, instance.refs, instance.context, scope);
        } catch (error) {
            scope?.close();
            throw error;
        }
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
    // Pre-resolve outputs once. Only pure scalar projections over immutable
    // defaults, literals and row fields can reuse the prior keyed projection.
    const scriptRows = [];
    for (const site of sites) {
        const deps = site.propDependencies;
        const local = deps && Object.values(site.args).every(arg => !arg.path || arg.path.startsWith("."));
        site.independent = local && !site.parent && !site.provider && !site.conditions.length
            && !site.reference && !site.ownsRefs;
        site.outputs = Object.entries(site.fields).map(([field, path]) => {
            if (site.list && path.startsWith(".") && site.types[field].endsWith("[]")) {
                scriptRows.push([site.list, path.slice(1)]);
            }
            const sources = local && (Object.prototype.hasOwnProperty.call(deps, field) ? deps[field] : [field])
                .map(name => site.args[name]?.path?.slice(1)).filter(Boolean);
            return {field, path: site.list ? path.slice(1) : path, sources};
        });
    }
    // A list with one unconditional, independent site needs no transport
    // update when the ordered source records still contain the same scalars.
    // Compare copies rather than identity: script code may edit rows in place.
    const independent = new Map();
    for (const site of sites) {
        if (site.list) independent.set(site.list,
            site.independent && !independent.has(site.list) ? site : null);
    }
    function sameRows(rows, prior) {
        if (!prior || prior.length !== rows.length) return false;
        for (let i = 0; i < rows.length; i++) {
            const row = rows[i], old = prior[i];
            const keys = Object.keys(row), before = Object.keys(old);
            if (keys.length !== before.length) return false;
            for (let j = 0; j < keys.length; j++) {
                const key = keys[j], v = row[key];
                if (key !== before[j] || typeof v === "object" || typeof v === "function"
                    || !Object.is(v, old[key])) return false;
            }
        }
        return true;
    }
    let stats;
    function project(inst, derivedOnly = false, previous) {
        // Multiple row outputs can depend on the same computed scalar.
        // Never share this cache with another row, handler or projection.
        if (!inst.row) return projectFields(inst, derivedOnly, previous);
        inst.projection = Object.create(null);
        try { projectFields(inst, derivedOnly, previous); }
        finally { inst.projection = undefined; }
    }
    function projectFields(inst, derivedOnly, previous) {
        const { site, row } = inst;
        for (const {field, path, sources} of site.outputs) {
            if (derivedOnly && !site.derived.includes(field)) continue;
            if (previous && sources && sources.every(key => Object.is(previous[key], row[key]))) {
                row[path] = previous[path];
                if (stats) stats.reused++;
                continue;
            }
            if (stats) stats.evaluated++;
            const current = inst.cells[field].value;
            // Optional arrays have no native scalar slot to initialize. Keep
            // an absent model undefined until the instance assigns it.
            if (current === undefined && site.types[field].endsWith("[]")) continue;
            const value = current ?? empty(site.types[field]);
            if (row) row[path] = value;
            else publish(path, value);
        }
    }
    const tracked = sites.some(site => site.reference);
    const refresh = __derivations.slice();
    const sync = () => {
        stats = globalThis.__rvBindingStats;
        let lifecycleChanged = false;
        if (tracked) rootRefs.begin();
        const keep = new Set();
        const rows = Object.create(null);
        const pending = [];
        for (const [target, source] of Object.entries(lists)) {
            const input = root(source).value.map(row => ({ ...row }));
            const site = independent.get(target);
            if (site && sameRows(input, site.snapshot)) {
                for (const id of site.ids) keep.add(id);
                if (stats) stats.reused += input.length * site.outputs.length;
                continue;
            }
            if (site) {
                site.snapshot = undefined;
                site.ids = [];
                pending.push([site, input.map(row => ({ ...row }))]);
            }
            rows[target] = input;
        }
        for (const site of sites) {
            const group = site.list ? rows[site.list] : [null];
            if (!group) continue;
            if (site.reference && site.list && !site.parentList) {
                const owner = site.parent ? live.get(getKey(site.parent, ""))?.refs : rootRefs;
                owner?.list(site.reference);
            }
            for (const row of group) {
                const key = row ? String(row[site.key]) : "";
                const id = getKey(site.id, key);
                const parentId = getKey(site.parent, site.parentList ? key : "");
                const providerId = site.provider && getKey(site.provider[0], site.provider[1] ? key : "");
                if (providerId && !keep.has(providerId)) continue;
                if (site.parent && !keep.has(parentId)) continue;
                if (!site.conditions.every(p => p.startsWith(".") ? row[p.slice(1)] : root(p).value)) continue;
                if (keep.has(id)) throw Error("Duplicate component key " + key);
                keep.add(id);
                if (site.ids) site.ids.push(id);
                let inst = live.get(id);
                const previous = inst?.row;
                if (!inst) {
                    inst = mount(site, key, row, live.get(parentId), providerId ? live.get(providerId).context : rootContext);
                    live.set(id, inst);
                    lifecycleChanged = true;
                }
                inst.row = row;
                if (tracked) {
                    inst.refs.begin();
                    if (site.reference) {
                        const owner = site.parent ? live.get(parentId).refs : rootRefs;
                        owner.add(site.reference, !!site.list && !site.parentList, inst.exposed);
                    }
                }
                if (row) row[site.generation.slice(1)] = inst.version;
                else publish(site.generation, inst.version);
                project(inst, false, previous);
            }
        }
        if (retire(keep)) lifecycleChanged = true;
        if (tracked) {
            rootRefs.commit();
            for (const inst of live.values()) inst.refs.commit();
        }
        // Descendants may register with their provider during setup or cleanup.
        // Publish the final counts and any template refs in this same frame.
        if (tracked || lifecycleChanged) {
            for (const inst of [...live.values()].reverse()) {
                if (lifecycleChanged && inst.context.values.size) project(inst);
                else if (inst.site.ownsRefs) project(inst, true);
            }
            for (const derive of refresh) derive();
        }
        // Array-valued fields are for script descendants, never native row properties.
        for (const [list, field] of scriptRows) {
            for (const row of rows[list]) delete row[field];
        }
        for (const [target, values] of Object.entries(rows)) root(target).value = values;
        for (const [site, input] of pending) site.snapshot = input;
    };
    globalThis.__rvNativeModel = (site, key, version, field, value) => {
        const inst = live.get(getKey(site, key));
        if (!inst?.active || String(inst.version) !== version) return;
        if (inst.site.args[field]?.supplied) inst.cells[field].value = value;
        else inst.notify(field, value);
    };
    __derivations.push(sync);
    return (site, name, key = "", version, listeners, ...args) => {
        // A native loop inside a single component sends a row key, not an instance key.
        const instance = live.get(getKey(site, key)) ?? live.get(getKey(site, ""));
        if (!instance?.active || String(instance.version) !== version) return;
        if (name.startsWith(":")) {
            const flag = instance.cells[name.slice(1)];
            flag.value = !flag.value;
        } else if (Object.hasOwn(instance.handlers[name], "__rvRow")) {
            instance.handlers[name].__rvRow(key,...args);
        } else instance.handlers[name](...args);
        // A live child and its lexical ancestors share the same mount lifetime.
        // Non-repeated owners of a repeated child have the empty row key.
        if (listeners) for (const [owner, handler] of listeners) {
            if (!owner) callbacks[handler](...(key ? [key] : []), ...args);
            else {
                const target = live.get(getKey(owner, key)) ?? live.get(getKey(owner, ""));
                if (target?.active) target.handlers[handler](...args);
            }
        }
    };
}
