// Worker-local synthetic events only. Rust supplies the path and phase order.
// A worker cannot prevent the default action of an already delivered UI event.
function __rvSyntheticTargets(call, live, reference) {
    const records = new Map();
    const normalize = options => typeof options === "boolean" ? options : !!options?.capture;
    function remove(token, entry) {
        entry.removed = true;
        const list = records.get(token);
        if (!list) return;
        const index = list.indexOf(entry);
        if (index >= 0) list.splice(index, 1);
        if (!list.length) records.delete(token);
    }
    function target(ref) {
        const token = ref.token;
        function find(type, callback, capture) {
            return records.get(token)?.find(l => l.type === type && l.callback === callback && l.capture === capture);
        }
        return Object.freeze({
            addEventListener(type, callback, options) {
                if (!live() || !ref.snapshot()) throw new Error("Unmounted synthetic event target");
                if (typeof type !== "string" || typeof callback !== "function") throw TypeError("Expected type and callback");
                const capture = normalize(options);
                if (find(type, callback, capture)) return;
                const list = records.get(token) || [];
                list.push({type, callback, capture, once: !!options?.once, passive: !!options?.passive});
                records.set(token, list);
            },
            removeEventListener(type, callback, options) {
                const entry = find(type, callback, normalize(options));
                if (entry) remove(token, entry);
            },
            dispatchEvent(init) {
                if (!live() || typeof init?.type !== "string") throw TypeError("Expected a live target and event initializer");
                const bubbles = !!init.bubbles, cancelable = !!init.cancelable;
                const plan = call("syntheticPlan", token, String(bubbles));
                if (!plan) {
                    records.delete(token);
                    throw new Error("Unmounted synthetic event target");
                }
                let stopped = false, immediate = false, passive = false, prevented = false;
                let current = null, phase = 0;
                const event = Object.freeze({
                    type: init.type, target: ref, isTrusted: false, bubbles, cancelable,
                    get currentTarget(){return current},
                    get eventPhase(){return phase},
                    get defaultPrevented(){return prevented},
                    preventDefault(){if (cancelable && !passive) prevented = true},
                    stopPropagation(){stopped = true},
                    stopImmediatePropagation(){immediate = stopped = true}
                });
                try {
                    for (const [id, at, capture, step] of plan) {
                        if (stopped || !live()) break;
                        const list = records.get(at);
                        if (!list) continue;
                        current = at === token ? ref : reference(id, at);
                        phase = step;
                        for (const entry of list.slice()) {
                            if (immediate || !live()) break;
                            if (entry.removed || entry.type !== event.type || entry.capture !== capture) continue;
                            if (entry.once) remove(at, entry);
                            passive = entry.passive;
                            entry.callback.call(current, event);
                        }
                    }
                } finally {
                    current = null;
                    phase = 0;
                    passive = false;
                }
                return !prevented;
            }
        });
    }
    return {target, clear: () => records.clear()};
}
