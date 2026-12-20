const listeners = new Map();
function forget(row) {
    row.unlink?.();
    listeners.delete(row.id);
    if (!listeners.size) {deliveries.delete(deliver);}
}
function detach(row) {
    call("unsubscribe",String(row.id));
    forget(row);
}
function deliver() {
    const [notices,retired] = call("events",JSON.stringify(Array.from(listeners.keys())));
    for (const notice of notices) {
        const row = listeners.get(notice.subscription);
        if (!row) continue;
        if (row.once) forget(row);
        const {subscription,...event}=notice;invoke(()=>row.fn.call(row.el,Object.freeze({...event,currentTarget:row.el})))
    }
    for (const id of retired) {
        const row = listeners.get(id);
        if (row) forget(row);
    }

}
function listener(el,type,fn,options,remove) {
    if(!live)return false;
    const signal=remove?undefined:cancellation(options);
    const once=!remove&&!!options?.once;
    let removed = false;
    const capture = typeof options === "boolean" ? options : !!options?.capture;
    if(!live||signal?.aborted)return false;
    for (const row of listeners.values()) {
        if (tokenOf(row.el)===tokenOf(el) && row.type===type && row.fn===fn && row.capture===capture) {
            if (remove) {
                // There can be a pending once delivery and a newer
                // registration of the same function at the same time.
                detach(row);
                removed = true;
                continue;
            }
            if (!row.once || call("subscribed",String(row.id))) return true;
        }
    }
    if (remove || fn==null) return removed;
    if (typeof fn!=="function") throw TypeError("Expected event callback");
    const id=call("subscription");
    if (!web(tokenOf(el),{subscribe:[type,capture,once,id]}))
        return false;
    const row={type,capture,once,el,fn,id};
    row.unlink=bindAbort(signal,()=>detach(row));
    listeners.set(id,row);
    deliveries.set(deliver,INPUT);
    return true;
}
