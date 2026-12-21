// Loaded once per component, before the application closure.
(() => {
    "use strict";
    globalThis.__rvDisposeSession = () => {};
    const load = globalThis.__rvLoad;
    const send = globalThis.__rvSend;
    const same = Object.is;
    const slots = [];
    const touched = [];
    const dirty = [];
    let count = 0;
    let reads = 0;
    const pages = [];
    globalThis.__rvPrime = (page, ...values) => { pages[page] = values };

    // A profiled batch may span multiple handlers and internal flushes.
    globalThis.__rvBeginProfile = () => {
        globalThis.__rvBindingStats = { evaluated: 0, reused: 0 };
    };
    globalThis.__rvEndProfile = () => {
        const stats = globalThis.__rvBindingStats;
        globalThis.__rvBindingStats = undefined;
        return stats.evaluated + "," + stats.reused;
    };

    globalThis.__rvInit = n => { count = n };
    function storage(index) {
        if (!Number.isInteger(index) || index < 0 || index >= count) throw Error("Invalid model index");
        return slots[index] ??= { bound: false, loaded: false, written: false, value: undefined, original: undefined };
    }
    function write(slot, index, next) {
        if (!slot.loaded) {
            // A blind assignment needs no copy of the previous host value.
            slot.loaded = true;
            touched.push(index);
        } else if (same(slot.value, next)) {
            return;
        }
        slot.value = next;
        if (!slot.written) {
            dirty.push(index);
            slot.written = true;
        }
    }
    // A projection can publish a scalar before any script asks for its ref.
    // Later readers share the same pending value and original-value tracking.
    globalThis.__rvProject = (index, next) => write(storage(index), index, next);
    globalThis.__rvRef = index => {
        const slot = storage(index);
        if (slot.bound) throw Error("Invalid model index");
        slot.bound = true;
        return Object.freeze({
            get value() {
                if (!slot.loaded) {
                    const page = pages[index >>> 7];
                    const prefetched = page && page[index & 127];
                    slot.value = slot.original = prefetched === undefined ? load(index) : prefetched;
                    reads++;
                    slot.loaded = true;
                    touched.push(index);
                }
                return slot.value;
            },
            set value(next) {
                write(slot, index, next);
            }
        });
    };

    // Written slots belong to the frame. Read-only inputs belong to one event.
    globalThis.__rvNext = () => {
        for (let j = 0; j < touched.length; j++) {
            const slot = slots[touched[j]];
            if (!slot.written) {
                slot.loaded = false;
                slot.value = slot.original = undefined;
            }
        }
        touched.length = pages.length = 0;
    };

    globalThis.__rvFlush = () => {
        globalThis.__rvDerive?.();
        let changes = 0;
        for (let j = 0; j < dirty.length; j++) {
            const i = dirty[j], slot = slots[i];
            if (slot.value === undefined) throw TypeError("Undefined model value at " + i);
            if (same(slot.value, slot.original)) {
                slot.loaded = slot.written = false;
                slot.value = slot.original = undefined;
            }
            else dirty[changes++] = i;
        }
        // Index/value pairs cost two scalar slots. Dense pages use one per model.
        // Bound argument lists even for very large components.
        if (changes === 1) {
            send(-1, dirty[0], slots[dirty[0]].value);
        } else if (changes > 1) {
            const packet = [];
            if (changes * 2 < count) {
                for (let j = 0; j < changes; j++) {
                    const i = dirty[j];
                    packet.push(i, slots[i].value);
                    if (packet.length === 128 || j + 1 === changes) {
                        send(-1, ...packet);
                        packet.length = 0;
                    }
                }
            } else {
                for (let start = 0; start < count; start += 128) {
                    for (let i = start; i < count && i < start + 128; i++) {
                        const slot = slots[i];
                        // Lazy components may have no reference yet. Keep their
                        // position in the dense page without staging a write.
                        packet.push(slot?.written ? slot.value : undefined);
                    }
                    send(start, ...packet);
                    packet.length = 0;
                }
            }
        }
        globalThis.__rvNext();
        for (let j = 0; j < dirty.length; j++) {
            const slot = slots[dirty[j]];
            slot.loaded = slot.written = false;
            slot.value = slot.original = undefined;
        }
        touched.length = dirty.length = pages.length = 0;
        const used = reads;
        reads = 0;
        return used;
    };
})();
